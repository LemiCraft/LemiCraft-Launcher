// A guess at why the game died, from what it printed: the player gets a sentence instead of a page of a log
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
pub struct Diagnosis {
    pub title: String,
    pub hint: String,
}

fn found(title: impl Into<String>, hint: &str) -> Option<Diagnosis> {
    Some(Diagnosis { title: title.into(), hint: hint.to_string() })
}

/// The text between `start` and the first of `stops` after it
fn after<'a>(text: &'a str, start: &str, stops: &[char]) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let rest = &text[from..];
    let end = rest.find(|c: char| stops.contains(&c)).unwrap_or(rest.len());
    let word = rest[..end].trim();
    (!word.is_empty() && word.chars().count() <= 60).then_some(word)
}

/// Rules go from the most specific to the most general; the first that fits answers
pub fn analyze(log: &str) -> Option<Diagnosis> {
    if log.contains("Could not reserve enough space") || log.contains("Error occurred during initialization of VM") {
        return found("Не удалось выделить столько памяти", "Уменьшите память в настройках: у компьютера её меньше");
    }
    if log.contains("java.lang.OutOfMemoryError") {
        return found("Игре не хватило памяти", "Увеличьте память в настройках или закройте лишние программы");
    }
    if log.contains("UnsupportedClassVersionError") {
        return found("Не подходит версия Java", "Обновите лаунчер, а если не помогло, удалите папку jvm в папке игры: лаунчер скачает нужную");
    }
    if log.contains("Incompatible mods found") || log.contains("Mod resolution failed") || log.contains("mods are incompatible") {
        return match after(log, "Mod '", &['\'', '\n']) {
            Some(name) => found(format!("Мод {name} не подходит к этой версии или другим модам"), "Отключите этот мод в разделе «Моды» или обновите набор"),
            None => found("Какие-то моды не подходят друг к другу", "Отключите последние добавленные моды в разделе «Моды»"),
        };
    }
    if log.contains("GLFW error") || log.contains("Pixel format not accelerated") || log.contains("Failed to create the GLFW window") {
        return found("Проблема с видеокартой или её драйвером", "Обновите драйвер видеокарты и запустите игру снова");
    }
    if log.contains("A fatal error has been detected by the Java Runtime Environment") || log.contains("EXCEPTION_ACCESS_VIOLATION") {
        return found("Сама Java аварийно завершилась", "Обновите драйвер видеокарты; если повторится, удалите папку jvm в папке игры");
    }
    if let Some(name) = after(log, "Mixin apply for mod ", &[' ', '\n']) {
        return found(format!("Мод {name} не смог загрузиться"), "Отключите его в разделе «Моды» или обновите набор");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(log: &str) -> String {
        analyze(log).map(|d| d.title).unwrap_or_default()
    }

    #[test]
    fn memory_problems_are_told_apart() {
        assert!(title("Exception in thread \"Render thread\" java.lang.OutOfMemoryError: Java heap space").contains("не хватило памяти"));
        assert!(title("Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap").contains("выделить"));
        // the start failure wins when both are in the text
        assert!(title("Could not reserve enough space ... java.lang.OutOfMemoryError").contains("выделить"));
    }

    #[test]
    fn a_mod_is_named_when_the_log_names_it() {
        let fabric = "Incompatible mods found!\n\t - Mod 'Sodium' (sodium) 0.5.8 requires version 1.21 of 'Minecraft', but only 26.2 is present";
        let d = analyze(fabric).unwrap();
        assert!(d.title.contains("Sodium"), "{}", d.title);
        assert!(title("Mixin apply for mod lithium failed lithium.mixins.json:x").contains("lithium"));
        assert!(title("Mod resolution failed").contains("Какие-то моды"));
        // a harmless mixin line must not hide a crash of Java itself
        assert!(title("Mixin apply for mod lithium failed\n# A fatal error has been detected by the Java Runtime Environment").contains("Java"));
    }

    #[test]
    fn java_video_and_vm_crashes() {
        assert!(title("java.lang.UnsupportedClassVersionError: x has been compiled by a more recent version").contains("версия Java"));
        assert!(title("GLFW error 65543: WGL: The driver does not appear to support OpenGL").contains("видеокарт"));
        assert!(title("# A fatal error has been detected by the Java Runtime Environment:\n# EXCEPTION_ACCESS_VIOLATION").contains("Java"));
    }

    #[test]
    fn an_ordinary_log_gives_no_answer() {
        assert_eq!(analyze("[13:05:54] [main/INFO]: Loading Minecraft 26.2 with Fabric Loader 0.20.1\n[13:06:09] [Render thread/INFO]: Stopping!"), None);
        assert_eq!(analyze(""), None);
    }

    #[test]
    fn a_name_that_is_not_one_is_not_used() {
        // an empty or a very long "name" does not go into the sentence
        assert!(title("Incompatible mods found!\nMod ''").contains("Какие-то моды"));
        let long = format!("Incompatible mods found!\nMod '{}'", "x".repeat(200));
        assert!(title(&long).contains("Какие-то моды"));
    }
}
