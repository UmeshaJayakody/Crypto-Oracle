//! The coins the app knows by name: CoinGecko id, Binance pair and news keywords.

pub struct CoinDef {
    /// CoinGecko id, also used in the app's URLs.
    pub id: &'static str,
    pub ticker: &'static str,
    /// Binance spot pair.
    pub pair: &'static str,
    pub name: &'static str,
    /// Whole words that mark a headline as being about this coin.
    pub keywords: &'static [&'static str],
}

const fn c(
    id: &'static str,
    ticker: &'static str,
    pair: &'static str,
    name: &'static str,
    keywords: &'static [&'static str],
) -> CoinDef {
    CoinDef { id, ticker, pair, name, keywords }
}

/// The coins the model is trained and tested on. Order matters: BTC must stay first.
pub const CORE: [CoinDef; 12] = [
    c("bitcoin", "BTC", "BTCUSDT", "Bitcoin", &["bitcoin", "btc", "satoshi"]),
    c("ethereum", "ETH", "ETHUSDT", "Ethereum", &["ethereum", "eth", "vitalik", "ether"]),
    c("binancecoin", "BNB", "BNBUSDT", "BNB", &["bnb", "binance coin"]),
    c("solana", "SOL", "SOLUSDT", "Solana", &["solana", "sol"]),
    c("ripple", "XRP", "XRPUSDT", "XRP", &["ripple", "xrp"]),
    c("dogecoin", "DOGE", "DOGEUSDT", "Dogecoin", &["dogecoin", "doge"]),
    c("cardano", "ADA", "ADAUSDT", "Cardano", &["cardano", "ada"]),
    c("avalanche-2", "AVAX", "AVAXUSDT", "Avalanche", &["avalanche", "avax"]),
    c("polkadot", "DOT", "DOTUSDT", "Polkadot", &["polkadot"]),
    c("chainlink", "LINK", "LINKUSDT", "Chainlink", &["chainlink"]),
    c("litecoin", "LTC", "LTCUSDT", "Litecoin", &["litecoin", "ltc"]),
    c("tron", "TRX", "TRXUSDT", "TRON", &["tron", "trx"]),
];

/// Coins that get news tags but are not part of the tested model.
pub const NEWS_ONLY: [CoinDef; 4] = [
    c("the-open-network", "GRAM", "GRAMUSDT", "Gram", &["toncoin", "telegram"]),
    c("shiba-inu", "SHIB", "SHIBUSDT", "Shiba Inu", &["shiba inu", "shib"]),
    c("uniswap", "UNI", "UNIUSDT", "Uniswap", &["uniswap"]),
    c("polygon-ecosystem-token", "POL", "POLUSDT", "Polygon", &["polygon", "matic"]),
];

pub fn known() -> impl Iterator<Item = &'static CoinDef> {
    CORE.iter().chain(NEWS_ONLY.iter())
}

pub fn by_id(id: &str) -> Option<&'static CoinDef> {
    known().find(|c| c.id.eq_ignore_ascii_case(id))
}

/// Accepts what a person would type: "bitcoin", "BTC", "btcusdt" or "Bitcoin".
pub fn lookup(text: &str) -> Option<&'static CoinDef> {
    let t = text.trim();
    known().find(|c| {
        c.id.eq_ignore_ascii_case(t)
            || c.ticker.eq_ignore_ascii_case(t)
            || c.pair.eq_ignore_ascii_case(t)
            || c.name.eq_ignore_ascii_case(t)
    })
}

/// More Binance pairs. The "stronger than the middle coin" model learns from them too, for up to
/// 7 days, because that tested better. Many of them later collapsed, were delisted or were
/// replaced, which the 12 tested coins cannot show: they all survived.
pub const EXTRA_PAIRS: [&str; 41] = [
    // Collapsed, delisted or replaced by a new coin.
    "LUNAUSDT", "FTTUSDT", "SRMUSDT", "WAVESUSDT", "OMGUSDT", "XMRUSDT", "MATICUSDT", "FTMUSDT",
    "EOSUSDT", "ANCUSDT", "MITHUSDT", "BTTUSDT", "NPXSUSDT", "HNTUSDT", "BTCSTUSDT", "BZRXUSDT",
    "KEEPUSDT", "NUUSDT", "TORNUSDT",
    // Older coins that still trade.
    "BCHUSDT", "XLMUSDT", "ATOMUSDT", "ETCUSDT", "ALGOUSDT", "VETUSDT", "ZECUSDT", "DASHUSDT",
    "XTZUSDT", "NEOUSDT", "IOTAUSDT", "ONTUSDT", "ZILUSDT", "ICXUSDT", "QTUMUSDT", "BATUSDT",
    "ZRXUSDT", "ENJUSDT", "THETAUSDT", "KAVAUSDT", "HBARUSDT", "CHZUSDT",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_accepts_common_spellings() {
        for t in ["bitcoin", "BTC", "btcusdt", " Bitcoin "] {
            assert_eq!(lookup(t).unwrap().pair, "BTCUSDT");
        }
        assert!(lookup("not-a-coin").is_none());
        assert_eq!(CORE[0].ticker, "BTC");
    }
}
