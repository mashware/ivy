//! Typed presentation choices and independently authorized allowance sources.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub bar_items: BarItems,
    pub percent: PercentMode,
    pub codex_sign_in: bool,
    pub codex_client: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PercentMode {
    #[default]
    Used,
    Left,
}

impl PercentMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "used" => Some(Self::Used),
            "left" => Some(Self::Left),
            _ => None,
        }
    }
    pub fn written(self) -> &'static str {
        match self {
            Self::Used => "used",
            Self::Left => "left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarItem {
    AgentDot,
    Claude5h,
    Reset,
    ClaudeWeekly,
    Codex5h,
    CostToday,
}
impl BarItem {
    pub const ALL: [Self; 6] = [
        Self::AgentDot,
        Self::Claude5h,
        Self::Reset,
        Self::ClaudeWeekly,
        Self::Codex5h,
        Self::CostToday,
    ];
    pub fn token(self) -> &'static str {
        match self {
            Self::AgentDot => "agent_dot",
            Self::Claude5h => "claude_5h",
            Self::Reset => "reset",
            Self::ClaudeWeekly => "claude_weekly",
            Self::Codex5h => "codex_5h",
            Self::CostToday => "cost_today",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarItems(u8);
impl Default for BarItems {
    fn default() -> Self {
        Self(0b11_1111)
    }
}
impl BarItems {
    pub fn contains(self, item: BarItem) -> bool {
        self.0 & (1 << item as u8) != 0
    }
    pub fn set(&mut self, item: BarItem, enabled: bool) {
        if enabled {
            self.0 |= 1 << item as u8;
        } else {
            self.0 &= !(1 << item as u8);
        }
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn parse(value: &str) -> Option<Self> {
        if value == "none" {
            return Some(Self(0));
        }
        let mut result = Self(0);
        for token in value.split(',') {
            let item = BarItem::ALL
                .into_iter()
                .find(|item| item.token() == token.trim())?;
            result.set(item, true);
        }
        Some(result)
    }
    pub fn written(self) -> String {
        if self.is_empty() {
            return "none".into();
        }
        BarItem::ALL
            .into_iter()
            .filter(|item| self.contains(*item))
            .map(BarItem::token)
            .collect::<Vec<_>>()
            .join(",")
    }
}
impl Usage {
    pub(super) fn apply(&mut self, key: &str, value: &str) -> Result<(), super::Missing> {
        let invalid = || super::Missing::InvalidValue {
            key: key.into(),
            value: value.into(),
        };
        match key {
            "usage.bar.items" => self.bar_items = BarItems::parse(value).ok_or_else(invalid)?,
            "usage.bar.percent" => self.percent = PercentMode::parse(value).ok_or_else(invalid)?,
            "usage.codex.sign_in" | "usage.codex.client" => {
                let enabled = match value {
                    "on" => true,
                    "off" => false,
                    _ => return Err(invalid()),
                };
                if key == "usage.codex.sign_in" {
                    self.codex_sign_in = enabled;
                } else {
                    self.codex_client = enabled;
                }
            }
            _ => return Err(super::Missing::UnknownKey(key.into())),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn usage_assignments_preserve_valid_values_and_warn_on_bad_tokens() {
        let (settings, warnings) = super::super::interpret("usage.bar.items=cost_today, reset,reset\nusage.bar.items=agent_dot,\nusage.bar.items=alien\nusage.bar.percent=left\nusage.bar.percent=remaining\nusage.codex.sign_in=on\nusage.codex.sign_in=true\nusage.codex.client=garbage\n").unwrap();
        assert_eq!(settings.usage.bar_items.written(), "reset,cost_today");
        assert_eq!(settings.usage.percent, PercentMode::Left);
        assert!(settings.usage.codex_sign_in);
        assert!(!settings.usage.codex_client);
        assert_eq!(warnings.total(), 5);
        for value in ["", ",", "none,reset", "reset,,cost_today"] {
            assert!(BarItems::parse(value).is_none());
        }
        assert_eq!(
            BarItems::default().written(),
            "agent_dot,claude_5h,reset,claude_weekly,codex_5h,cost_today"
        );
        assert!(BarItems::parse("none").unwrap().is_empty());
        assert_eq!(
            super::super::interpret("").unwrap().0.usage,
            Usage::default()
        );
    }
    #[test]
    fn usage_document_patches_and_reset_keep_unrelated_content() {
        let source = "\u{feff}# keep\r\nfuture=yes\r\nusage.bar.items=reset\r\nusage.bar.items=alien\r\nusage.codex.client=on\r\n";
        let mut doc = super::super::document::Document::new(source.into());
        assert_eq!(doc.text(), source);
        let field = doc
            .fields
            .iter_mut()
            .find(|f| f.key == "usage.bar.items")
            .unwrap();
        assert_eq!(field.value, "reset");
        field.value = "none".into();
        let text = doc.text();
        assert!(text.starts_with("\u{feff}# keep\r\nfuture=yes\r\n"));
        assert_eq!(text.matches("usage.bar.items").count(), 1);
        let (settings, warnings) = super::super::interpret(&text).unwrap();
        assert!(settings.usage.bar_items.is_empty());
        assert!(settings.usage.codex_client);
        assert_eq!(warnings.total(), 1);
        doc.defaults();
        let text = doc.text();
        assert!(text.contains("future=yes\r\n"));
        assert!(!text.contains("usage."));
        assert_eq!(
            super::super::interpret(&text).unwrap().0.usage,
            Usage::default()
        );
    }
}
