//! English and French texts. The app follows the Windows display language.
use std::sync::OnceLock;

/// The same text in English, then in French.
pub type Text = (&'static str, &'static str);

crate::dynamic! { "kernel32.dll":
    fn GetUserDefaultUILanguage() -> u16;
}

/// LOGILITE_LANG=en or fr overrides the Windows language.
pub fn french() -> bool {
    static FRENCH: OnceLock<bool> = OnceLock::new();
    *FRENCH.get_or_init(|| match std::env::var("LOGILITE_LANG").as_deref() {
        Ok("fr") => true,
        Ok("en") => false,
        _ => unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x0C },
    })
}

pub fn tr(t: Text) -> &'static str { if french() { t.1 } else { t.0 } }

/// `format!` with an English and a French version.
macro_rules! t {
    ($en:literal, $fr:literal $(, $arg:expr)*) => {
        if $crate::lang::french() { format!($fr $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}
