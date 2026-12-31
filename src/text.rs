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
        preface: "AdzerSound settings\nTo change a setting, remove # at the start of its line\nDecimal values take a point, for example: 1.6\nSettings are saved with the file, the program then reconnects\nIf a setting is wrong, for example text instead of a number, the program uses the default value",
        common: "For all receivers and TVs",
        own: "these values replace the common ones",
        range: ["from", "to"],
        day: "days",
        about: [
            "Sound delay. With a short one the speakers follow pause and seek at once,\nwith a long one the music breaks up less often.",
            "How much the program adds to the delay when the music keeps breaking up.\nA bigger value ends the breaks sooner, a smaller one keeps the delay shorter.",
            "How soon after the music starts the program shortens the delay to the value above.\nUntil then the receiver plays with its own, longer one. If the value is too small, the sound may vanish.",
            "The delay grows when the music breaks up twice within this time.\nWith a bigger value rare breaks are enough, with a smaller one only frequent ones count.",
            "Several breaks in a row within this time count as one.\nWith a smaller value the delay grows sooner, with a bigger one the music breaks up a few more times first.",
            "How much + and − in the Delay menu change the delay.",
            "Silence before the music while the TV gets ready to play. With a bigger value the music starts later.\nIncrease it if the music breaks up right at the start. The program raises a value that is too small.",
            "How long to wait for the chosen receiver if it is off. Turn it on within this time and the music plays on it,\nlater you may have to choose it in the menu again.\nWith a big value the music may also start on a TV you turned on to watch a film.",
            "How soon a receiver that is gone gets the offline mark in the menu.\nWith a small value a working receiver may get it too if it answers late.",
            "How soon a receiver that is gone leaves the menu.\nWhen it is back, the program finds the delay for it anew.",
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
        preface: "Настройки AdzerSound\nЧтобы изменить параметр, уберите # в начале строки\nДробные значения — через точку, например: 1.6\nПараметры сохраняются вместе с файлом, программа при этом переподключается\nЕсли в параметре ошибка, например текст вместо числа, программа использует значение по умолчанию",
        common: "Для всех ресиверов и телевизоров",
        own: "эти значения действуют вместо общих",
        range: ["от", "до"],
        day: "дней",
        about: [
            "Задержка звука. Чем она меньше, тем быстрее колонки отзываются на паузу и перемотку.\nЧем больше, тем реже прерывается музыка.",
            "Сколько программа прибавит к задержке, если музыка прерывается снова и снова.\nС большим значением прерывания закончатся раньше, с маленьким задержка вырастет меньше.",
            "Через сколько после начала музыки программа уменьшит задержку до значения выше.\nДо этого ресивер играет со своей, большей. Если значение слишком маленькое, звук может пропасть.",
            "Задержка вырастет, если за это время музыка прервётся дважды.\nС большим значением хватит и редких прерываний, с маленьким нужны частые.",
            "Несколько прерываний подряд за это время считаются одним.\nС маленьким значением задержка вырастет раньше, с большим музыка сначала прервётся ещё несколько раз.",
            "На сколько меняют задержку «+» и «−» в меню «Задержка».",
            "Тишина перед музыкой, пока телевизор готовится играть. С большим значением музыка начнётся позже.\nУвеличьте, если музыка прерывается в самом начале. Слишком маленькое значение программа увеличит сама.",
            "Сколько ждать выбранный ресивер, если он выключен. Включите его за это время, и музыка пойдёт на него сама,\nпозже его, возможно, придётся выбрать в меню ещё раз.\nС большим значением музыка может заиграть и на телевизоре, который включили посмотреть фильм.",
            "Через сколько пропавший ресивер получит в меню отметку «не в сети».\nС маленьким значением её может получить и включённый, если он ответит не сразу.",
            "Через сколько пропавший ресивер исчезнет из меню.\nКогда он вернётся, программа подберёт для него задержку заново.",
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
    pub common: &'static str,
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
