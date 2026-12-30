use crate::format::{Format, STEPS};
use crate::palette::COLOURS;

pub static LANGUAGES: [Text; 2] = [
    Text {
        code: "en",
        name: "English",
        point: ".",
        bit: "bit",
        kilohertz: "kHz",
        second: "s",
        lag: "delay",
        steps: ["Maximum", "Excellent", "Optimal", "Economy", "Minimal"],
        quality: "Quality",
        own_quality: "Custom",
        delay: "Delay",
        advice: "If the music stutters, increase the delay",
        retune: "Reset",
        title: "Name",
        own_title: "Custom…",
        colour: "Color",
        colours: ["Green", "Yellow", "Orange", "Red", "Teal", "Blue", "Purple"],
        language: "Language",
        autostart: "Start with Windows",
        connect: "Connect to the receiver on start",
        exit: "Exit",
        leave: "Close AdzerSound?",
        left: "The receiver will stop playing the sound of this computer. To open the program again, find AdzerSound in the Start menu.",
        running: "AdzerSound is already running",
        place: "Its icon is next to the Windows clock, possibly behind the arrow.",
        save: "Save",
        cancel: "Cancel",
        local: "Sound on this computer",
        choose: "Choose a receiver",
        joining: "{name} is connecting, up to a minute",
        missing: "{name} is offline",
        busy: "{name} is disconnected",
        refused: "{name} rejected the sound",
    },
    Text {
        code: "ru",
        name: "Русский",
        point: ",",
        bit: "бит",
        kilohertz: "кГц",
        second: "с",
        lag: "задержка",
        steps: [
            "Максимальное",
            "Отличное",
            "Оптимальное",
            "Экономичное",
            "Минимальное",
        ],
        quality: "Качество",
        own_quality: "Своё",
        delay: "Задержка",
        advice: "Если музыка заикается, увеличьте задержку",
        retune: "Сброс",
        title: "Имя",
        own_title: "Своё…",
        colour: "Цвет",
        colours: [
            "Зелёный",
            "Жёлтый",
            "Оранжевый",
            "Красный",
            "Бирюзовый",
            "Синий",
            "Фиолетовый",
        ],
        language: "Язык",
        autostart: "Запускать с Windows",
        connect: "Подключать ресивер при запуске",
        exit: "Выход",
        leave: "Закрыть AdzerSound?",
        left: "Ресивер перестанет играть звук компьютера. Чтобы открыть программу снова, найдите AdzerSound в меню «Пуск».",
        running: "AdzerSound уже работает",
        place: "Её значок — у часов Windows, возможно, за стрелкой.",
        save: "Сохранить",
        cancel: "Отмена",
        local: "Звук на компьютере",
        choose: "Выберите ресивер",
        joining: "{name} подключается, до минуты",
        missing: "{name} не в сети",
        busy: "{name} отключён",
        refused: "{name} не принял звук",
    },
];

pub struct Text {
    pub code: &'static str,
    pub name: &'static str,
    point: &'static str,
    bit: &'static str,
    kilohertz: &'static str,
    second: &'static str,
    lag: &'static str,
    pub steps: [&'static str; STEPS.len()],
    pub quality: &'static str,
    pub own_quality: &'static str,
    pub delay: &'static str,
    pub advice: &'static str,
    pub retune: &'static str,
    pub title: &'static str,
    pub own_title: &'static str,
    pub colour: &'static str,
    pub colours: [&'static str; COLOURS.len()],
    pub language: &'static str,
    pub autostart: &'static str,
    pub connect: &'static str,
    pub exit: &'static str,
    pub leave: &'static str,
    pub left: &'static str,
    pub running: &'static str,
    pub place: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub local: &'static str,
    pub choose: &'static str,
    pub joining: &'static str,
    pub missing: &'static str,
    pub busy: &'static str,
    pub refused: &'static str,
}

impl Text {
    pub fn bits(&self, bits: u16) -> String {
        format!("{bits} {}", self.bit)
    }

    pub fn hertz(&self, rate: u32) -> String {
        let number = (rate as f64 / 1000.0).to_string();
        format!("{} {}", self.number(&number), self.kilohertz)
    }

    fn seconds(&self, value: f64) -> String {
        format!("{} {}", self.number(&format!("{value:.1}")), self.second)
    }

    pub fn step(&self, value: f64) -> String {
        let number = format!("{value:+.1}").replace('-', "−");
        format!("{} {}", self.number(&number), self.second)
    }

    pub fn sound(&self, format: Format, lag: Option<f64>) -> String {
        let sound = format!("{} {}", self.bits(format.bits), self.hertz(format.rate));
        match lag {
            Some(lag) => format!("{sound}, {} {}", self.lag, self.seconds(lag)),
            None => sound,
        }
    }

    fn number(&self, number: &str) -> String {
        number.replace('.', self.point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_is_named_with_units_and_decimal_point_of_language() {
        let format = Format::new(44_100, 16);
        for (text, (sound, more, less)) in LANGUAGES.iter().zip([
            ("16 bit 44.1 kHz, delay 0.6 s", "+0.1 s", "−0.1 s"),
            ("16 бит 44,1 кГц, задержка 0,6 с", "+0,1 с", "−0,1 с"),
        ]) {
            assert_eq!(text.sound(format, Some(0.6)), sound);
            assert_eq!([text.step(0.1), text.step(-0.1)], [more, less]);
        }
    }
}
