//! Changing a bar by the words `palette desktop bar` takes.

use anyhow::{Context, Result, bail};

use super::Bar;

impl Bar {
    /// A side as the settings spell it (`centre` too).
    pub fn side_name(side: &str) -> &str {
        if side == "centre" { "center" } else { side }
    }

    /// A pill's own colour and opacity; `bar` gives either back to the bar's. No opacity leaves
    /// it as it is.
    pub fn set_pill_colour(
        &mut self,
        pill: usize,
        colour: &str,
        opacity: Option<&str>,
    ) -> Result<()> {
        let pill = &mut self.pills[pill];
        pill.colour = if colour == "bar" { "" } else { colour }.into();
        match opacity {
            None => {}
            Some("bar") => pill.opacity = None,
            Some(o) => {
                pill.opacity = Some(
                    o.parse()
                        .with_context(|| format!("`{o}`: an opacity 0 to 100"))?,
                )
            }
        }
        Ok(())
    }

    /// Hide every `kind` item in Performance mode, or show it again. Never the theme pill.
    pub fn hide_in_performance(&mut self, kind: &str, on: bool) -> Result<()> {
        let mut found = false;
        for item in self.pills.iter_mut().flat_map(|p| &mut p.items) {
            if item.kind == kind && kind != "palette" {
                item.hide_in_performance = on;
                found = true;
            }
        }
        if !found {
            bail!("the bar has no `{kind}` (palette desktop bar pills)");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Bar, KindId, Pill};

    fn bar() -> Bar {
        Bar {
            pills: vec![
                Pill::of("left", &[KindId::Cpu, KindId::Palette]),
                Pill::of("right", &[KindId::Cpu]),
            ],
            ..Bar::default()
        }
    }

    #[test]
    fn bar_gives_a_colour_or_an_opacity_back() {
        let mut b = bar();
        b.set_pill_colour(1, "red", Some("80")).unwrap();
        assert_eq!(
            (b.pills[1].colour.as_str(), b.pills[1].opacity),
            ("red", Some(80))
        );
        b.set_pill_colour(1, "bar", None).unwrap();
        assert_eq!(
            (b.pills[1].colour.as_str(), b.pills[1].opacity),
            ("", Some(80))
        );
        b.set_pill_colour(1, "none", Some("bar")).unwrap();
        assert_eq!(
            (b.pills[1].colour.as_str(), b.pills[1].opacity),
            ("none", None)
        );
        assert!(b.set_pill_colour(1, "red", Some("x")).is_err());
        assert_eq!(b.pills[0], bar().pills[0]);
    }

    #[test]
    fn hiding_covers_every_pill_but_not_the_theme() {
        let mut b = bar();
        b.hide_in_performance("cpu", true).unwrap();
        let hidden: Vec<bool> = b
            .pills
            .iter()
            .flat_map(|p| &p.items)
            .map(|i| i.hide_in_performance)
            .collect();
        assert_eq!(hidden, [true, false, true]);
        assert!(b.hide_in_performance("palette", true).is_err());
        assert!(b.hide_in_performance("clock", true).is_err());
    }
}
