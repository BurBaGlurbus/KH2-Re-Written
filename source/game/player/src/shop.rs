//! The shop's rules: FUN_1402a21c0 and FUN_14029f9a0's quantity step, and the
//! trade (FUN_140302500, FUN_140302470). No refusal message exists: a good the
//! rules refuse only plays the error sound.

/// A stock count's cap, and munny's (FUN_14029f9a0, FUN_140302470).
pub const STOCK_CAP: u32 = 99;
pub const MUNNY_CAP: u32 = 999_999;

/// FUN_14029c860's test at the goods row: a good can be bought or sold.
pub fn can_trade(buying: bool, stock: u32, buy: u32, sell: u32, munny: u32) -> bool {
    if buying {
        stock < STOCK_CAP && buy <= munny
    } else {
        sell != 0
    }
}

/// FUN_14029f9a0: quantity `q` after a step of `d`, or `None` when it doesn't
/// change.
pub fn step_quantity(
    q: u32,
    d: i32,
    buying: bool,
    stock: u32,
    munny: u32,
    price: u32,
) -> Option<u32> {
    let (limit, have) = if buying {
        (STOCK_CAP, stock + q)
    } else {
        (stock, q)
    };
    if q < 2 && d < 1 {
        return None;
    }
    let lower = |q: u32, d: i32| ((q as i32 + d).max(1)) as u32;
    if have >= limit {
        return (d < 0).then(|| lower(q, d));
    }
    if d < 0 {
        return Some(lower(q, d));
    }
    let mut d = d as u32;
    if buying && munny < price.saturating_mul(q + d) {
        let room = munny.saturating_sub(price.saturating_mul(q));
        if room < price || price == 0 {
            return None;
        }
        d = room / price;
    }
    let mut next = q + d;
    if buying && next + stock >= limit {
        next = limit - stock;
    }
    if !buying && next >= limit {
        next = limit;
    }
    Some(next)
}

/// Munny after a trade (FUN_1402a21c0; a sale caps, a purchase doesn't floor).
pub fn munny_after(munny: u32, total: u32, buying: bool) -> u32 {
    if buying {
        munny.saturating_sub(total)
    } else {
        munny.saturating_add(total).min(MUNNY_CAP)
    }
}

/// Stock after a trade (FUN_1403c3fe0, FUN_1403c4a40 floors at 0).
pub fn stock_after(stock: u32, quantity: u32, buying: bool) -> u32 {
    if buying {
        (stock + quantity).min(STOCK_CAP)
    } else {
        stock.saturating_sub(quantity)
    }
}
