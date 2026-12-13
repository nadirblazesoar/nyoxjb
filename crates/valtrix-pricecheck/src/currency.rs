//! Currencies a trade listing can be priced in (the trade site's price filter list)
//! and conversion to the internal unit of value, the exalted orb.

use serde::{Deserialize, Serialize};
use valtrix_poe_data::trade_data::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Currency {
    Exalted,
    Divine,
    Chaos,
    Regal,
    Alchemy,
    Vaal,
    Annulment,
    Augmentation,
    Transmutation,
    Mirror,
    Chance,
}

impl Currency {
    pub const ALL: [Currency; 11] = [
        Currency::Exalted,
        Currency::Divine,
        Currency::Chaos,
        Currency::Regal,
        Currency::Alchemy,
        Currency::Vaal,
        Currency::Annulment,
        Currency::Augmentation,
        Currency::Transmutation,
        Currency::Mirror,
        Currency::Chance,
    ];

    /// The currencies a price can always be shown in. Others join them when similar items
    /// are listed in them.
    pub const MAIN: [Currency; 3] = [Currency::Exalted, Currency::Chaos, Currency::Divine];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Id used by the trade site in listing prices (`"exalted"`, `"annul"`, …).
    pub fn trade_id(self) -> &'static str {
        match self {
            Self::Exalted => "exalted",
            Self::Divine => "divine",
            Self::Chaos => "chaos",
            Self::Regal => "regal",
            Self::Alchemy => "alch",
            Self::Vaal => "vaal",
            Self::Annulment => "annul",
            Self::Augmentation => "aug",
            Self::Transmutation => "transmute",
            Self::Mirror => "mirror",
            Self::Chance => "chance",
        }
    }

    pub fn from_trade_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.trade_id() == id)
    }

    /// Compact label (`ex`, `div`, `annul`, …).
    pub fn short(self) -> &'static str {
        match self {
            Self::Exalted => "ex",
            Self::Divine => "div",
            other => other.trade_id(),
        }
    }

    /// Official name (trade site static data; the game's own names for languages
    /// other than English and Russian) in the given language.
    pub fn name(self, lang: Lang) -> &'static str {
        let (en, ru) = match self {
            Self::Exalted => ("Exalted Orb", "Сфера возвышения"),
            Self::Divine => ("Divine Orb", "Божественная сфера"),
            Self::Chaos => ("Chaos Orb", "Сфера хаоса"),
            Self::Regal => ("Regal Orb", "Сфера царей"),
            Self::Alchemy => ("Orb of Alchemy", "Сфера алхимии"),
            Self::Vaal => ("Vaal Orb", "Сфера ваал"),
            Self::Annulment => ("Orb of Annulment", "Сфера отмены"),
            Self::Augmentation => ("Orb of Augmentation", "Сфера усиления"),
            Self::Transmutation => ("Orb of Transmutation", "Сфера превращения"),
            Self::Mirror => ("Mirror of Kalandra", "Зеркало Каландры"),
            Self::Chance => ("Orb of Chance", "Сфера удачи"),
        };
        match lang {
            Lang::En => en,
            Lang::Ru => ru,
            _ => valtrix_poe_data::l10n::name(en, lang),
        }
    }
}

/// The currency most of the prices are in; on a tie, the one that gets there first.
pub fn most_common(currencies: impl IntoIterator<Item = Currency>) -> Option<Currency> {
    let mut counts: Vec<(Currency, usize)> = Vec::new();
    for c in currencies {
        match counts.iter_mut().find(|(k, _)| *k == c) {
            Some((_, n)) => *n += 1,
            None => counts.push((c, 1)),
        }
    }
    let most = counts.iter().map(|(_, n)| *n).max()?;
    counts.into_iter().find(|(_, n)| *n == most).map(|(c, _)| c)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub amount: f64,
    pub currency: Currency,
}

/// Exchange rates: value of one unit of each currency in exalted orbs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rates {
    /// Indexed by [`Currency::index`].
    pub ex_per_unit: [f64; 11],
    /// True when rates are placeholders (demo), not market data.
    pub is_demo: bool,
}

impl Rates {
    /// Placeholder rates used only by the demo market. NOT market data: the live
    /// stage takes them from GGG's Currency Exchange.
    pub const DEMO: Rates = Rates {
        // ex, div, chaos, regal, alch, vaal, annul, aug, transmute, mirror, chance
        ex_per_unit: [1.0, 300.0, 12.0, 0.6, 0.35, 2.0, 9.0, 0.12, 0.06, 250_000.0, 8.0],
        is_demo: true,
    };

    /// Value of one unit of `c` in exalted orbs.
    pub fn rate(&self, c: Currency) -> f64 {
        self.ex_per_unit[c.index()]
    }

    pub fn to_exalted(&self, p: Price) -> f64 {
        p.amount * self.rate(p.currency)
    }

    pub fn from_exalted(&self, ex: f64, currency: Currency) -> f64 {
        ex / self.rate(currency)
    }

    /// The currency to show a price in when similar items are listed in `listed`: that
    /// one if the amount stays readable, else as [`Self::display`].
    pub fn display_as_listed(&self, ex: f64, listed: Option<Currency>) -> Currency {
        listed
            .filter(|c| (0.1..10_000.0).contains(&self.from_exalted(ex, *c)))
            .unwrap_or_else(|| self.display(ex).currency)
    }

    /// Picks the most readable currency for a value: divine above one divine, else exalted.
    pub fn display(&self, ex: f64) -> Price {
        let div = self.rate(Currency::Divine);
        if ex >= div {
            Price {
                amount: ex / div,
                currency: Currency::Divine,
            }
        } else {
            Price {
                amount: ex,
                currency: Currency::Exalted,
            }
        }
    }
}

/// Formats an amount compactly: `1.2k`, `35`, `2.4`, `0.35`.
pub fn format_amount(v: f64) -> String {
    let a = v.abs();
    if a >= 10_000.0 {
        format!("{:.0}k", v / 1000.0)
    } else if a >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else if a >= 100.0 {
        format!("{v:.0}")
    } else if a >= 10.0 {
        let s = format!("{v:.1}");
        s.trim_end_matches(".0").to_owned()
    } else if a >= 1.0 {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        format!("{v:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_amount(2.4), "2.4");
        assert_eq!(format_amount(35.0), "35");
        assert_eq!(format_amount(1234.0), "1.2k");
        assert_eq!(format_amount(0.35), "0.35");
    }

    #[test]
    fn conversions_roundtrip() {
        let r = Rates::DEMO;
        let ex = r.to_exalted(Price {
            amount: 2.0,
            currency: Currency::Divine,
        });
        assert_eq!(ex, 600.0);
        assert_eq!(r.display(ex).currency, Currency::Divine);
        assert_eq!(r.display(50.0).currency, Currency::Exalted);
    }

    #[test]
    fn price_is_shown_in_the_currency_of_the_listings() {
        use Currency::*;
        let r = Rates::DEMO; // 1 chaos = 12 ex, 1 divine = 300 ex
        let listed = most_common([Exalted, Chaos, Chaos, Divine]);
        assert_eq!(listed, Some(Chaos));
        assert_eq!(r.display_as_listed(12.0, listed), Chaos);
        assert_eq!(most_common([Exalted, Chaos]), Some(Exalted), "tie: the first one");
        assert_eq!(most_common([]), None);
        for c in [Regal, Annulment, Augmentation, Transmutation] {
            assert_eq!(r.display_as_listed(12.0, Some(c)), c);
        }
        // Unreadable (0.01 div): the usual choice.
        assert_eq!(r.display_as_listed(3.0, Some(Divine)), Exalted);
        assert_eq!(r.display_as_listed(600.0, None), Divine);
    }

    #[test]
    fn trade_ids_roundtrip() {
        for c in Currency::ALL {
            assert_eq!(Currency::from_trade_id(c.trade_id()), Some(c));
            assert_eq!(Currency::ALL[c.index()], c);
        }
        let annul = Price {
            amount: 3.0,
            currency: Currency::Annulment,
        };
        assert_eq!(Rates::DEMO.to_exalted(annul), 27.0);
    }
}
