/// Strips a leading UTF-8 BOM that Windows editors may prepend to JSON files.
pub(crate) fn strip_utf8_bom(raw: &str) -> &str {
  raw.trim_start_matches('\u{feff}')
}

#[cfg(test)]
mod tests {
  use super::strip_utf8_bom;

  #[test]
  fn strips_leading_bom_only() {
    assert_eq!(strip_utf8_bom("\u{feff}{}"), "{}");
    assert_eq!(strip_utf8_bom("{}"), "{}");
    assert_eq!(strip_utf8_bom(" \u{feff}{} "), " \u{feff}{} ");
  }
}
