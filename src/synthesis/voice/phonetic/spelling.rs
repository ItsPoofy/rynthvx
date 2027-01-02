use super::{PhoneticMap, Result, VoiceError};
use crate::model::Language;

impl PhoneticMap {
    pub(crate) fn model_token(&self, language: &str, system: &str, xsampa: &str) -> Result<String> {
        let native = |s: &str| self.index(language, s).map(|i| self.rows[i].token.as_str());
        let uses_romanization = Language::parse(language).is_some_and(|l| !l.phone_set().ends_with("-xsampa"));
        let (first, second) = if uses_romanization { (system, xsampa) } else { (xsampa, system) };
        let mut target = native(first);
        if target.is_none() && !uses_romanization {
            let unmarked = xsampa.trim_end_matches(['+', '-', '^']).trim_end_matches("_o");
            if let Some(rest) = xsampa.strip_suffix('}') {
                target = native(&format!(":{rest}_}}"));
            }
            if let Some(rest) = xsampa.strip_suffix('~') {
                target = native(&format!("{rest}_~"));
            }
            if let Some(rest) = unmarked.strip_prefix(':') {
                target = target.or_else(|| native(rest));
            }
            if unmarked.len() > 1 && unmarked.as_bytes()[0] == unmarked.as_bytes()[1] && unmarked.is_ascii() {
                target = target.or_else(|| native(&unmarked[1..]));
            }
            target = target.or_else(|| native(unmarked));
        }
        let target = target.or_else(|| native(second)).or_else(|| {
            let simple = if uses_romanization {
                if system.chars().count() == 2 && system.chars().next() == system.chars().last() {
                    &system[..system.len()/2]
                } else {
                    system.strip_suffix('x').unwrap_or(system).trim_start_matches('-')
                }
            } else {
                xsampa
            };
            let mut matches = self.symbols(language).iter().filter(|s|s.eq_ignore_ascii_case(simple));
            let only = matches.next()?;
            matches.next().is_none().then_some(only.as_str())
        }).ok_or_else(|| VoiceError::new(format!("No {language} descriptor for {system}")))?;
        Ok(if target == system {
            target.to_owned()
        } else {
            super::super::resource_phone_token(system, target)
        })
    }
}