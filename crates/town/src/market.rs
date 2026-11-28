//! Trading one resource for another. The more markets a player owns, the better the rates.

use realm_core::ResourceKind;

/// A completed or quoted exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub give: ResourceKind,
    pub get: ResourceKind,
    /// How much of `give` changes hands. Never more than was offered: the part of an offer
    /// too small to buy another whole unit stays with the player.
    pub paid: i64,
    pub received: i64,
}

/// Why a trade is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeError {
    /// The player owns no town with a market.
    NoMarket,
    SameResource,
    /// The offer is not positive.
    BadAmount,
    /// The offer is too small to buy a single unit.
    TooLittle,
    /// The player does not hold the amount offered.
    CannotAfford,
}

/// What one unit of a resource is worth in gold before the market takes its share.
pub fn gold_value(kind: ResourceKind) -> i64 {
    match kind {
        ResourceKind::Gold => 1,
        ResourceKind::Timber | ResourceKind::Stone => 150,
        ResourceKind::Aether | ResourceKind::Glimmer | ResourceKind::Brimsalt => 300,
    }
}

/// The market's price factor in percent: what is handed over is worth this much of what
/// comes back. `None` without a market.
pub fn markup_percent(markets: u32) -> Option<i64> {
    match markets {
        0 => None,
        1 => Some(300),
        2 => Some(250),
        3 => Some(220),
        _ => Some(200),
    }
}

/// The exchange a player with `markets` markets gets for offering `offered` of `give`.
/// Does not check what the player holds.
pub fn quote(
    markets: u32,
    give: ResourceKind,
    get: ResourceKind,
    offered: i64,
) -> Result<Trade, TradeError> {
    quote_at(markup_percent(markets).ok_or(TradeError::NoMarket)?, give, get, offered)
}

/// The price factor of a trading post on the adventure map: worse than any town market.
pub const TRADING_POST_MARKUP: i64 = 400;

/// The exchange at a price factor of `markup` percent, see [`markup_percent`].
pub fn quote_at(
    markup: i64,
    give: ResourceKind,
    get: ResourceKind,
    offered: i64,
) -> Result<Trade, TradeError> {
    if give == get {
        return Err(TradeError::SameResource);
    }
    if offered <= 0 {
        return Err(TradeError::BadAmount);
    }
    // Widened so that no offer can overflow.
    let unit_price = i128::from(gold_value(get)) * i128::from(markup);
    let unit_worth = i128::from(gold_value(give)) * 100;
    let received = i128::from(offered) * unit_worth / unit_price;
    if received == 0 {
        return Err(TradeError::TooLittle);
    }
    // Rounded up, so splitting a trade into small ones never gains anything.
    let paid = (received * unit_price + unit_worth - 1) / unit_worth;
    Ok(Trade {
        give,
        get,
        paid: i64::try_from(paid).map_err(|_| TradeError::BadAmount)?,
        received: i64::try_from(received).map_err(|_| TradeError::BadAmount)?,
    })
}

/// The least of `give` that buys `wanted` units of `get`.
pub fn price_of(
    markets: u32,
    give: ResourceKind,
    get: ResourceKind,
    wanted: i64,
) -> Result<i64, TradeError> {
    price_at(markup_percent(markets).ok_or(TradeError::NoMarket)?, give, get, wanted)
}

/// The least of `give` that buys `wanted` units of `get` at a price factor of `markup`.
pub fn price_at(
    markup: i64,
    give: ResourceKind,
    get: ResourceKind,
    wanted: i64,
) -> Result<i64, TradeError> {
    if give == get {
        return Err(TradeError::SameResource);
    }
    if wanted <= 0 {
        return Err(TradeError::BadAmount);
    }
    let unit_price = i128::from(gold_value(get)) * i128::from(markup);
    let unit_worth = i128::from(gold_value(give)) * 100;
    let paid = (i128::from(wanted) * unit_price + unit_worth - 1) / unit_worth;
    i64::try_from(paid).map_err(|_| TradeError::BadAmount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResourceKind::*;

    #[test]
    fn needs_a_market_two_resources_and_a_real_offer() {
        assert_eq!(quote(0, Gold, Timber, 1000), Err(TradeError::NoMarket));
        assert_eq!(quote(1, Gold, Gold, 1000), Err(TradeError::SameResource));
        assert_eq!(quote(1, Gold, Timber, 0), Err(TradeError::BadAmount));
        assert_eq!(quote(1, Gold, Timber, -5), Err(TradeError::BadAmount));
        assert_eq!(quote(1, Gold, Timber, 449), Err(TradeError::TooLittle));
    }

    #[test]
    fn only_what_buys_whole_units_is_taken() {
        let t = quote(1, Gold, Timber, 1000).expect("trade");
        assert_eq!((t.received, t.paid), (2, 900));
        let t = quote(1, Timber, Gold, 7).expect("trade");
        assert_eq!((t.received, t.paid), (350, 7));
    }

    #[test]
    fn more_markets_give_better_rates_up_to_four() {
        let got = |markets| quote(markets, Gold, Stone, 90_000).expect("trade").received;
        assert!(got(1) < got(2) && got(2) < got(3) && got(3) < got(4));
        assert_eq!(got(4), got(9));
    }

    #[test]
    fn trading_there_and_back_always_loses() {
        for markets in 1..=5 {
            for give in ResourceKind::ALL {
                for get in ResourceKind::ALL.into_iter().filter(|&g| g != give) {
                    let there = quote(markets, give, get, 100_000).expect("there");
                    let back = quote(markets, get, give, there.received).expect("back");
                    assert!(back.received < there.paid, "{markets} {give:?} {get:?}");
                }
            }
        }
    }

    #[test]
    fn the_price_buys_exactly_what_was_asked_and_no_less_would() {
        for markets in 1..=4 {
            for (give, get) in [(Gold, Aether), (Timber, Stone), (Brimsalt, Gold)] {
                let wanted = if get == Gold { 1000 } else { 7 };
                let price = price_of(markets, give, get, wanted).expect("price");
                assert!(quote(markets, give, get, price).expect("trade").received >= wanted);
                let short = quote(markets, give, get, price - 1).map_or(0, |t| t.received);
                assert!(short < wanted);
            }
        }
    }

    #[test]
    fn huge_offers_do_not_overflow() {
        assert!(quote(4, Aether, Gold, i64::MAX).is_err());
    }
}
