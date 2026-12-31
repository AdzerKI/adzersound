Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace AdzerSound {
    public class Receiver : IDisposable {
        const double Reserve = 2.5;
        const string Schemas = "urn:schemas-upnp-org:";
        static readonly string[] Services = { "AVTransport", "RenderingControl", "ConnectionManager" };
        readonly HttpListener listener = new HttpListener();
        readonly HttpClient client = new HttpClient { Timeout = Timeout.InfiniteTimeSpan };
        readonly string refused;
        readonly object gate = new object();
        string uri = "";
        int turn;
        double got, played;
        volatile bool closed;

        public string Place { get; }
        public string Mime { get; private set; } = "";
        public string State { get; private set; } = "STOPPED";
        public int Stops { get; private set; }
        public double Played { get { lock (gate) return played; } }

        public Receiver(string refused) {
            this.refused = refused;
            var free = new TcpListener(IPAddress.Loopback, 0);
            free.Start();
            Place = $"http://127.0.0.1:{((IPEndPoint)free.LocalEndpoint).Port}/";
            free.Stop();
            listener.Prefixes.Add(Place);
            listener.Start();
            new Thread(Listen) { IsBackground = true }.Start();
        }

        public void Dispose() {
            closed = true;
            Halt();
            listener.Close();
        }

        void Listen() {
            try {
                while (true) {
                    var context = listener.GetContext();
                    var question = new StreamReader(context.Request.InputStream).ReadToEnd();
                    var action = (context.Request.Headers["SOAPACTION"] ?? "").Trim('"').Split('#');
                    var answer = Encoding.UTF8.GetBytes(action.Length < 2 ? Describe() : Wrap(action[1], action[0], Act(action[1], question)));
                    context.Response.ContentType = "text/xml; charset=\"utf-8\"";
                    context.Response.OutputStream.Write(answer, 0, answer.Length);
                    context.Response.Close();
                }
            } catch (Exception) when (closed) { }
        }

        static string Describe() {
            var services = new StringBuilder();
            foreach (var name in Services)
                services.Append($"<service><serviceType>{Schemas}service:{name}:1</serviceType><controlURL>/{name}</controlURL></service>");
            return $"<root xmlns=\"{Schemas}device-1-0\"><device><deviceType>{Schemas}device:MediaRenderer:1</deviceType>"
                + $"<friendlyName>Living room</friendlyName><UDN>uuid:none</UDN><serviceList>{services}</serviceList></device></root>";
        }

        static string Wrap(string action, string kind, string body) {
            return "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>"
                + $"<u:{action}Response xmlns:u=\"{kind}\">{body}</u:{action}Response></s:Body></s:Envelope>";
        }

        string Act(string action, string question) {
            switch (action) {
                case "GetProtocolInfo": return "<Sink>http-get:*:audio/wav:*,http-get:*:audio/flac:*</Sink>";
                case "GetVolume": return "<CurrentVolume>10</CurrentVolume>";
                case "GetMute": return "<CurrentMute>0</CurrentMute>";
                case "GetTransportInfo": return $"<CurrentTransportState>{State}</CurrentTransportState>";
                case "GetPositionInfo": return $"<TrackURI>{uri}</TrackURI><RelTime>{TimeSpan.FromSeconds((int)Played):c}</RelTime>";
                case "SetAVTransportURI":
                    Halt();
                    uri = Regex.Match(question, "<CurrentURI>(.*?)</CurrentURI>").Groups[1].Value;
                    Mime = Regex.Match(question, @"http-get:\*:([^:]+):").Groups[1].Value;
                    break;
                case "Play" when Mime != refused:
                    State = "TRANSITIONING";
                    var own = turn;
                    new Thread(() => Read(own)) { IsBackground = true }.Start();
                    new Thread(() => Play(own)) { IsBackground = true }.Start();
                    break;
                case "Stop": Halt(); break;
            }
            return "";
        }

        void Halt() {
            lock (gate) {
                turn++;
                got = played = 0;
                State = "STOPPED";
            }
        }

        void Read(int own) {
            try {
                using var stream = client.GetStreamAsync(uri).Result;
                var part = new byte[4096];
                stream.ReadExactly(part, 0, 44);
                double pace = part[0] == 'R'
                    ? BitConverter.ToInt32(part, 28)
                    : ((part[18] << 12) | (part[19] << 4) | (part[20] >> 4)) * ((((part[20] & 1) << 4) | (part[21] >> 4)) + 1) / 4;
                for (int size; own == turn && (size = stream.Read(part, 0, part.Length)) > 0;)
                    lock (gate) if (own == turn) got += size / pace;
            } catch (Exception) { }
        }

        void Play(int own) {
            var last = DateTime.UtcNow;
            while (own == turn) {
                Thread.Sleep(5);
                var now = DateTime.UtcNow;
                lock (gate) {
                    if (own != turn) return;
                    if (State == "PLAYING") {
                        played += (now - last).TotalSeconds;
                        if (played > got) {
                            played = got;
                            State = "TRANSITIONING";
                            Stops++;
                        }
                    } else if (got - played > Reserve) State = "PLAYING";
                }
                last = now;
            }
        }
    }

    [StructLayout(LayoutKind.Sequential)] public struct Property { public Guid Kind; public int Number; }
    [StructLayout(LayoutKind.Sequential)] public struct Text { public long Kind; public IntPtr Words, Rest; }

    [ComImport, Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IPolicyConfig {
        void GetMixFormat();
        void GetDeviceFormat();
        void ResetDeviceFormat();
        void SetDeviceFormat();
        void GetProcessingPeriod();
        void SetProcessingPeriod();
        void GetShareMode();
        void SetShareMode();
        void GetPropertyValue();
        void SetPropertyValue([MarshalAs(UnmanagedType.LPWStr)] string device, int effects, ref Property property, ref Text value);
        void SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string device, int role);
        void SetEndpointVisibility([MarshalAs(UnmanagedType.LPWStr)] string device, int visible);
    }

    public static class Output {
        const long WideString = 31;
        static readonly Guid Policy = new Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9");
        static readonly Guid Device = new Guid("a45c254e-df1c-4efd-8020-67d146a850e0");

        static IPolicyConfig Open() {
            return (IPolicyConfig)Activator.CreateInstance(Type.GetTypeFromCLSID(Policy));
        }

        static string Whole(string id) {
            return "{0.0.0.00000000}." + id;
        }

        public static void Rename(string id, string name) {
            var property = new Property { Kind = Device, Number = 2 };
            var text = new Text { Kind = WideString, Words = Marshal.StringToCoTaskMemUni(name), Rest = IntPtr.Zero };
            try { Open().SetPropertyValue(Whole(id), 0, ref property, ref text); }
            finally { Marshal.FreeCoTaskMem(text.Words); }
        }

        public static void Hide(string id) {
            Open().SetEndpointVisibility(Whole(id), 0);
        }
    }

    public static class Menu {
        const uint Tray = 6002, RightUp = 0x0205, Down = 2, Up = 4, Handle = 0x01E1, ByPosition = 0x0400;
        const int LongerThanMenuShowDelay = 700;
        [StructLayout(LayoutKind.Sequential)] struct Sides { public int Left, Top, Right, Bottom; }
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string title);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint row, StringBuilder text, int length, uint way);
        [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
        [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr window, IntPtr menu, uint row, out Sides sides);
        [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr word, IntPtr argument);
        [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr word, IntPtr argument);
        [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
        [DllImport("user32.dll")] static extern void mouse_event(uint action, int x, int y, uint data, UIntPtr extra);

        static IntPtr Icon() {
            return FindWindowEx(IntPtr.Zero, IntPtr.Zero, "tray_icon_app", null);
        }

        static bool Find(string name, out Sides sides) {
            for (var popup = IntPtr.Zero; (popup = FindWindowEx(IntPtr.Zero, popup, "#32768", null)) != IntPtr.Zero;) {
                var menu = SendMessage(popup, Handle, IntPtr.Zero, IntPtr.Zero);
                for (uint row = 0; row < GetMenuItemCount(menu); row++) {
                    var text = new StringBuilder(256);
                    GetMenuString(menu, row, text, text.Capacity, ByPosition);
                    if (text.ToString() == name) return GetMenuItemRect(IntPtr.Zero, menu, row, out sides);
                }
            }
            sides = default;
            return false;
        }

        public static string Status() {
            var text = new StringBuilder(256);
            GetWindowText(Icon(), text, text.Capacity);
            return text.ToString();
        }

        public static bool Open() {
            var window = Icon();
            return window != IntPtr.Zero && PostMessage(window, Tray, IntPtr.Zero, (IntPtr)RightUp);
        }

        public static bool Shows(string name) {
            return Find(name, out _);
        }

        public static bool Press(string name) {
            if (!Find(name, out var sides)) return false;
            SetCursorPos((sides.Left + sides.Right) / 2, (sides.Top + sides.Bottom) / 2);
            Thread.Sleep(LongerThanMenuShowDelay);
            mouse_event(Down, 0, 0, 0, UIntPtr.Zero);
            mouse_event(Up, 0, 0, 0, UIntPtr.Zero);
            return true;
        }
    }
}
'@

function Enter-Menu([string[]]$path) {
    foreach ($name in $path) { Wait-Until { [AdzerSound.Menu]::Press($name) } 10 }
}
