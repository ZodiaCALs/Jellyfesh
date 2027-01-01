//! The language Jellyfesh is shown in (ADR-0055): what Settings › Appearance ›
//! Language offers, which of its languages the system asks for, and what the C
//! library is told. gettext, GTK and Pango read the language once, as the
//! process starts, so the app keeps the choice in a file of its own (the core
//! starts later) and starts again when it changes.

/// A language Jellyfesh has words in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    SimplifiedChinese,
    TraditionalChinese,
    Japanese,
}

impl Language {
    pub const ALL: [Language; 4] = [
        Language::English,
        Language::SimplifiedChinese,
        Language::TraditionalChinese,
        Language::Japanese,
    ];

    /// Its tag (BCP 47), as the core takes it (`Core::set_language`).
    pub const fn tag(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::SimplifiedChinese => "zh-Hans",
            Language::TraditionalChinese => "zh-Hant",
            Language::Japanese => "ja",
        }
    }

    /// Its tag as a plugin's settings have it (`localized_settings_schema`);
    /// `None` for English, which they are written in.
    pub const fn schema_tag(self) -> Option<&'static str> {
        match self {
            Language::English => None,
            Language::SimplifiedChinese => Some("zh-Hans"),
            Language::TraditionalChinese => Some("zh-TW"),
            Language::Japanese => Some("ja-JP"),
        }
    }

    /// Its name in its own words.
    pub const fn own_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::SimplifiedChinese => "简体中文",
            Language::TraditionalChinese => "繁體中文",
            Language::Japanese => "日本語",
        }
    }

    /// Its catalogue (`po/LINGUAS`), as `LANGUAGE` names it.
    const fn catalogue(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::SimplifiedChinese => "zh_CN",
            Language::TraditionalChinese => "zh_TW",
            Language::Japanese => "ja",
        }
    }

    /// The locales that write dates and numbers its way, the best first. Few
    /// computers have those of other languages than their own.
    pub const fn locales(self) -> &'static [&'static str] {
        match self {
            Language::English => &["en_GB.UTF-8", "en_US.UTF-8", "C.UTF-8"],
            Language::SimplifiedChinese => &["zh_CN.UTF-8", "zh_SG.UTF-8"],
            Language::TraditionalChinese => &["zh_TW.UTF-8", "zh_HK.UTF-8"],
            Language::Japanese => &["ja_JP.UTF-8"],
        }
    }

    /// The language a locale or a tag is in (`zh_HK.UTF-8`, `ja-JP`), if
    /// Jellyfesh has it.
    pub fn of(locale: &str) -> Option<Language> {
        let base = locale.trim().split(['.', '@']).next()?;
        let mut parts = base.split(['_', '-']);
        let language = parts.next()?.to_ascii_lowercase();
        let rest: Vec<String> = parts.map(str::to_ascii_uppercase).collect();
        let has = |part: &str| rest.iter().any(|r| r == part);
        match language.as_str() {
            "en" => Some(Language::English),
            "ja" => Some(Language::Japanese),
            "zh" if has("TW") || has("HK") || has("MO") || has("HANT") => Some(Language::TraditionalChinese),
            "zh" => Some(Language::SimplifiedChinese),
            _ => None,
        }
    }

    /// A day as the language writes it, where no locale of the computer does.
    pub fn date(self, year: i32, month: i32, day: i32) -> String {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        match self {
            Language::English => {
                let name = usize::try_from(month - 1)
                    .ok()
                    .and_then(|m| MONTHS.get(m))
                    .unwrap_or(&"");
                format!("{day} {name} {year}")
            }
            _ => format!("{year}年{month}月{day}日"),
        }
    }
}

/// What the person chose in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Choice {
    /// What the system says.
    #[default]
    System,
    Of(Language),
}

impl Choice {
    /// The choices in the order Settings lists them.
    pub const ALL: [Choice; 5] = [
        Choice::System,
        Choice::Of(Language::English),
        Choice::Of(Language::SimplifiedChinese),
        Choice::Of(Language::TraditionalChinese),
        Choice::Of(Language::Japanese),
    ];

    /// The word the app keeps it as.
    pub const fn word(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Of(language) => language.tag(),
        }
    }

    /// The choice kept as `word`; System for anything else.
    pub fn from_word(word: &str) -> Choice {
        Choice::ALL
            .into_iter()
            .find(|c| c.word() == word.trim())
            .unwrap_or_default()
    }
}

/// What the environment says about the language.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Environment {
    /// `LANGUAGE`: a list, the first first.
    pub languages: String,
    /// `LC_ALL`, `LC_MESSAGES` or `LANG`, the first that says something.
    pub locale: String,
}

impl Environment {
    fn list(&self) -> impl Iterator<Item = &str> {
        self.languages.split(':').map(str::trim).filter(|l| !l.is_empty())
    }

    /// The C locale: gettext translates nothing then, whatever `LANGUAGE` says,
    /// and from glibc 2.39 nothing in C.UTF-8 either.
    pub fn is_plain(&self) -> bool {
        let name = self.locale.trim().split('.').next().unwrap_or_default();
        name.is_empty() || name == "C" || name == "POSIX"
    }
}

/// The locales to translate in on a computer whose own is the C locale, in
/// which gettext translates nothing: any other will do, since `LANGUAGE` says
/// which language it takes. C.UTF-8 is for an older glibc, and the last.
pub fn translating() -> Vec<&'static str> {
    const PLAIN: &str = "C.UTF-8";
    let all = Language::ALL.iter().flat_map(|language| language.locales());
    all.copied()
        .filter(|locale| *locale != PLAIN)
        .chain([PLAIN])
        .collect()
}

/// What the app tells the C library as it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The language the app is in.
    pub language: Language,
    /// What `LANGUAGE` has to say for it; `None` leaves it as it is.
    pub languages: Option<String>,
    /// The locales to take for dates, numbers and the shapes of letters: the
    /// chosen language's. Empty with System, whose own count.
    pub locales: &'static [&'static str],
}

/// The plan for `choice`.
///
/// With System it is the first of the system's languages that Jellyfesh has,
/// and English where it has none. gettext is helped twice: it knows no English
/// catalogue and would go on to the next language of the list, and for a
/// Chinese region without a catalogue (Hong Kong, Singapore) it needs the one
/// that reads the same.
pub fn plan(choice: Choice, environment: &Environment) -> Plan {
    if let Choice::Of(language) = choice {
        return Plan {
            language,
            languages: Some(language.catalogue().to_owned()),
            locales: language.locales(),
        };
    }
    let asked: Vec<&str> = if environment.is_plain() {
        Vec::new()
    } else if environment.list().next().is_some() {
        environment.list().collect()
    } else {
        vec![environment.locale.trim()]
    };
    let found = asked
        .iter()
        .enumerate()
        .find_map(|(i, l)| Some((i, Language::of(l)?)));
    let Some((index, language)) = found else {
        return Plan {
            language: Language::English,
            languages: None,
            locales: &[],
        };
    };
    let own = asked[index].split(['.', '@']).next().unwrap_or_default();
    let languages = match language {
        Language::English if index + 1 < asked.len() => Some(asked[..=index].join(":")),
        Language::English => None,
        _ if own == language.catalogue() || own.starts_with("ja") => None,
        _ => {
            let mut list: Vec<&str> = asked[..=index].to_vec();
            list.push(language.catalogue());
            list.extend(&asked[index + 1..]);
            Some(list.join(":"))
        }
    };
    Plan {
        language,
        languages,
        locales: &[],
    }
}

/// Where the app was when it was asked to start again, handed to the new
/// process in one variable of the environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reopen {
    /// The page, as the `show` action names it (`settings:appearance`).
    pub page: String,
    /// How far it was scrolled, in px.
    pub scrolled: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl Reopen {
    pub fn to_text(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.page,
            self.scrolled,
            self.width,
            self.height,
            u8::from(self.maximized)
        )
    }

    pub fn parse(text: &str) -> Option<Reopen> {
        let mut words = text.split(' ');
        let page = words.next()?.to_owned();
        let mut number = || words.next()?.parse::<i32>().ok();
        Some(Reopen {
            page,
            scrolled: number()?.max(0),
            width: number()?,
            height: number()?,
            maximized: number()? == 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(languages: &str, locale: &str) -> Plan {
        plan(
            Choice::System,
            &Environment {
                languages: languages.into(),
                locale: locale.into(),
            },
        )
    }

    #[test]
    fn the_choices_are_kept_by_their_words() {
        let words: Vec<&str> = Choice::ALL.iter().map(|c| c.word()).collect();
        assert_eq!(words, ["system", "en", "zh-Hans", "zh-Hant", "ja"]);
        for choice in Choice::ALL {
            assert_eq!(Choice::from_word(&format!("{}\n", choice.word())), choice);
        }
        assert_eq!(Choice::from_word(""), Choice::System);
        assert_eq!(Choice::from_word("fr"), Choice::System);
    }

    #[test]
    fn the_c_locale_translates_nothing() {
        let plain = |locale: &str| {
            Environment {
                languages: "ja".into(),
                locale: locale.into(),
            }
            .is_plain()
        };
        for locale in ["", "C", "POSIX", "C.UTF-8", "C.utf8"] {
            assert!(plain(locale), "{locale}");
        }
        assert!(!plain("en_US.UTF-8") && !plain("cs_CZ.UTF-8"));
        let others = translating();
        assert!(others.contains(&"en_US.UTF-8") && others.contains(&"ja_JP.UTF-8"));
        assert_eq!(others.iter().filter(|l| l.starts_with("C.")).count(), 1);
        assert_eq!(others.last(), Some(&"C.UTF-8"));
    }

    #[test]
    fn a_chosen_language_has_its_catalogue_and_locales() {
        let chosen = |language| plan(Choice::Of(language), &Environment::default());
        let japanese = chosen(Language::Japanese);
        assert_eq!(japanese.languages.as_deref(), Some("ja"));
        assert_eq!(japanese.locales, ["ja_JP.UTF-8"]);
        assert_eq!(
            chosen(Language::TraditionalChinese).languages.as_deref(),
            Some("zh_TW")
        );
        // English has no catalogue: gettext finds none and shows the sources' words.
        assert_eq!(chosen(Language::English).languages.as_deref(), Some("en"));
        for choice in Choice::ALL.into_iter().skip(1) {
            let plan = plan(choice, &Environment::default());
            assert_eq!(Language::of(plan.language.catalogue()), Some(plan.language));
            assert_eq!(choice.word(), plan.language.tag());
        }
    }

    #[test]
    fn the_systems_language_is_found_in_its_lists() {
        assert_eq!(system("", "ja_JP.UTF-8").language, Language::Japanese);
        assert_eq!(system("", "zh_CN.UTF-8").language, Language::SimplifiedChinese);
        assert_eq!(system("", "en_US.UTF-8").language, Language::English);
        assert_eq!(system("", "de_DE.UTF-8").language, Language::English);
        // The list counts before the locale.
        assert_eq!(system("ja:en", "en_US.UTF-8").language, Language::Japanese);
        assert_eq!(system("de:ja", "de_DE.UTF-8").language, Language::Japanese);
        // Nothing is translated in the C locale.
        assert_eq!(system("ja", "C").language, Language::English);
        assert_eq!(system("ja", "").language, Language::English);
        // What was right already stays as it is.
        for (languages, locale) in [
            ("", "ja_JP.UTF-8"),
            ("", "zh_CN.UTF-8"),
            ("zh_TW:zh", "zh_TW.UTF-8"),
            ("", "en_US.UTF-8"),
            ("de:fr", "de_DE.UTF-8"),
        ] {
            assert_eq!(system(languages, locale).languages, None, "{languages} {locale}");
            assert!(system(languages, locale).locales.is_empty());
        }
    }

    #[test]
    fn gettext_is_helped_where_it_would_go_wrong() {
        // English first, Chinese second: gettext would show Chinese.
        let plan = system("en_US:en:zh_CN:zh", "en_US.UTF-8");
        assert_eq!(plan.language, Language::English);
        assert_eq!(plan.languages.as_deref(), Some("en_US"));
        // Hong Kong reads the Traditional Chinese of Taiwan, Singapore the Simplified.
        let plan = system("", "zh_HK.UTF-8");
        assert_eq!(plan.language, Language::TraditionalChinese);
        assert_eq!(plan.languages.as_deref(), Some("zh_HK.UTF-8:zh_TW"));
        let plan = system("zh_SG:en", "zh_SG.UTF-8");
        assert_eq!(plan.languages.as_deref(), Some("zh_SG:zh_CN:en"));
    }

    #[test]
    fn tags_of_locales() {
        assert_eq!(Language::of("zh_Hant_HK"), Some(Language::TraditionalChinese));
        assert_eq!(Language::of("zh-Hans"), Some(Language::SimplifiedChinese));
        assert_eq!(Language::of("ja_JP.UTF-8@euro"), Some(Language::Japanese));
        assert_eq!(Language::of("en"), Some(Language::English));
        assert_eq!(Language::of("fr_FR"), None);
        assert_eq!(Language::of(""), None);
    }

    #[test]
    fn a_day_in_each_language() {
        assert_eq!(Language::English.date(2026, 12, 31), "31 Dec 2026");
        for language in [
            Language::SimplifiedChinese,
            Language::TraditionalChinese,
            Language::Japanese,
        ] {
            assert_eq!(language.date(2026, 2, 3), "2026年2月3日");
        }
    }

    #[test]
    fn the_place_survives_the_restart() {
        let place = Reopen {
            page: "settings:appearance".into(),
            scrolled: 1_840,
            width: 1_200,
            height: 780,
            maximized: true,
        };
        assert_eq!(Reopen::parse(&place.to_text()), Some(place));
        assert_eq!(Reopen::parse("settings"), None);
        assert_eq!(Reopen::parse(""), None);
    }
}
