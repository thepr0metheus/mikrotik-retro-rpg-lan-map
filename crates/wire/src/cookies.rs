//! The cookies a browser sends.

/// One value out of a `Cookie` field.
pub struct Cookies;

impl Cookies {
    /// The value of `name` in the field's text, its quotes off, or `None`. A site reads only the cookies it set itself, so a
    /// piece that is no `name=value` is stepped over: to drop the whole field for one would read nothing of ours because of another site's mistake.
    pub fn get(field: &str, name: &str) -> Option<String> {
        field.split(';').find_map(|piece| {
            let (key, value) = piece.split_once('=')?;
            (key.trim() == name).then(|| Self::unquoted(value.trim()))
        })
    }

    fn unquoted(value: &str) -> String {
        let inner = value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(value);
        inner.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_found_among_the_others_quotes_off() {
        let field = "theme=dark; site_owner=\"123.abc\"; site_agent=a@b";
        assert_eq!(Cookies::get(field, "site_owner").as_deref(), Some("123.abc"));
        assert_eq!(Cookies::get(field, "site_agent").as_deref(), Some("a@b"));
        assert_eq!(Cookies::get(field, "none"), None);
    }

    #[test]
    fn a_piece_that_is_no_pair_does_not_hide_the_rest() {
        assert_eq!(Cookies::get("broken; x=1", "x").as_deref(), Some("1"));
    }
}
