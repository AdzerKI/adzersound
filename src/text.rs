use crate::format::{Codec, Format, STEPS};
use crate::palette::COLOURS;
use crate::parameters::{LIMITS, Unit};
use std::ops::RangeInclusive;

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
        codec: "Codec",
        auto: "Auto",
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
        parameters: "Advanced settings…",
        preface: "AdzerSound settings\nTo change a setting, remove # at the start of its line\nDecimal values take a point, for example: 1.6\nTo save the settings, save this file, the program then reconnects\nIf a setting is wrong, for example text instead of a number, the program uses the default value",
        own: "these values replace the common ones",
        range: ["from", "to"],
        day: "days",
        about: [
            "Sound delay. The smaller the value, the faster the response, but the less stable the sound.\nThe best setting is the smallest value without breaks in the sound.",
            "Step by which the delay grows automatically when the sound is unstable (breaks up).",
            "Time after the start of the sound when the program shortens the delay to the value of delay.\nUntil then the receiver uses its own, longer delay. With a value that is too small the sound may vanish.",
            "Longest time between two breaks in the sound at which the delay grows automatically.\nThe bigger the value, the rarer the breaks that make the delay grow.",
            "Time after a break in the sound during which new breaks do not count.\nThe smaller the value, the sooner the delay grows.",
            "Step of + and − in the Delay menu.",
            "Silence before the sound while the TV gets ready to play. The smaller the value, the sooner the sound starts.\nIncrease the value if the sound breaks up right at the start. The program raises a value that is too small.",
            "Time to wait for a receiver that is off. If it is turned on within this time, the program connects to it by itself,\nlater you may have to choose it in the menu again.\nWith a big value the program may connect to a TV turned on to watch a film.",
            "Time after which a receiver that is gone gets the offline mark in the menu.\nWith a small value a working receiver may get it too if it answers late.",
            "Time after which a receiver that is gone leaves the menu.\nWhen it is back, the program finds the delay for it anew.",
        ],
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
        codec: "Кодек",
        auto: "Авто",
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
        parameters: "Расширенные настройки…",
        preface: "Настройки AdzerSound\nДля изменения параметра уберите # в начале строки\nДробные значения — через точку, например: 1.6\nДля сохранения параметров сохраните этот файл, программа при сохранении переподключается\nЕсли в параметре ошибка, например текст вместо числа, то программа использует значение по умолчанию",
        own: "эти значения действуют вместо общих",
        range: ["от", "до"],
        day: "дней",
        about: [
            "Задержка звука. Чем значение меньше, тем быстрее отклик, но и тем нестабильнее работа.\nСамая лучшая настройка — минимальное значение параметра без прерываний звука.",
            "Шаг автоматического увеличения задержки при нестабильной работе (прерываниях звука).",
            "Время после начала звука, через которое программа уменьшает задержку до значения delay.\nДо этого ресивер использует свою, большую задержку. При слишком маленьком значении звук может пропасть.",
            "Наибольшее время между двумя прерываниями звука, при котором задержка увеличивается автоматически.\nЧем значение больше, тем более редкие прерывания увеличивают задержку.",
            "Время после прерывания звука, в течение которого новые прерывания не учитываются.\nЧем значение меньше, тем раньше увеличится задержка.",
            "Шаг изменения задержки кнопками «+» и «−» в меню «Задержка».",
            "Тишина перед началом звука, пока телевизор готовится к воспроизведению. Чем значение меньше, тем раньше начнётся звук.\nУвеличьте значение, если звук прерывается в самом начале. Слишком маленькое значение программа увеличит сама.",
            "Время ожидания выключенного ресивера. Если включить его за это время, программа подключится к нему сама,\nпозже его, возможно, придётся выбрать в меню ещё раз.\nПри большом значении программа может подключиться к телевизору, который включили для просмотра фильма.",
            "Время, через которое пропавший ресивер получает в меню отметку «не в сети».\nПри маленьком значении её может получить и включённый ресивер, если ответит не сразу.",
            "Время, через которое пропавший ресивер исчезает из меню.\nКогда он вернётся, программа подберёт для него задержку заново.",
        ],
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
    pub codec: &'static str,
    pub auto: &'static str,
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
    pub parameters: &'static str,
    pub preface: &'static str,
    pub own: &'static str,
    range: [&'static str; 2],
    day: &'static str,
    pub about: [&'static str; LIMITS.len()],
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
        let number = format!("{value:+}").replace('-', "−");
        format!("{} {}", self.number(&number), self.second)
    }

    pub fn limits(&self, unit: Unit, range: &RangeInclusive<f64>) -> String {
        let [from, to] = self.range;
        let unit = match unit {
            Unit::Second => self.second,
            Unit::Day => self.day,
        };
        format!("{from} {} {to} {} {unit}", range.start(), range.end())
    }

    pub fn sound(&self, format: Format) -> String {
        format!("{} {}", self.bits(format.bits), self.hertz(format.rate))
    }

    pub fn stream(&self, codec: Codec, format: Format, lag: Option<f64>) -> String {
        let sound = [codec.name().to_owned(), self.bits(format.bits)];
        let lag = lag.map(|lag| format!("{} {}", self.lag, self.seconds(lag)));
        let parts = sound.into_iter().chain([self.hertz(format.rate)]);
        parts.chain(lag).collect::<Vec<_>>().join(" | ")
    }

    fn number(&self, number: &str) -> String {
        number.replace('.', self.point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_named_with_units_and_decimal_point_of_language() {
        let format = Format::new(44_100, 16);
        for (text, (stream, more, less)) in LANGUAGES.iter().zip([
            ("FLAC | 16 bit | 44.1 kHz | delay 0.6 s", "+0.1 s", "−0.1 s"),
            (
                "FLAC | 16 бит | 44,1 кГц | задержка 0,6 с",
                "+0,1 с",
                "−0,1 с",
            ),
        ]) {
            assert_eq!(text.stream(Codec::Flac, format, Some(0.6)), stream);
            assert_eq!([text.step(0.1), text.step(-0.1)], [more, less]);
        }
    }
}
