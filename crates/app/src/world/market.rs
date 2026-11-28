//! The market: a framed dialog over the town for trading one resource for another. The
//! rules and rates live in [`GameSession`].

use super::format::resource_name;
use super::paint;
use super::widgets::{Ui, BODY, SMALL, TINY};
use crate::style::{self, BAD, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_core::{PlayerId, ResourceKind};
use realm_game::{GameError, GameSession, Trade};

/// What the open dialog has chosen.
#[derive(Clone, Copy, Debug)]
pub struct Dialog {
    pub give: ResourceKind,
    pub get: ResourceKind,
    /// Steps along the slider, see [`amount_for`].
    pub lots: i64,
    /// The slider is being dragged.
    dragging: bool,
    /// Whose rates apply.
    pub rates: Rates,
}

/// Where the trade is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rates {
    /// A town market: better the more markets the player owns.
    #[default]
    Town,
    /// A trading post on the map: poorer rates, no market needed.
    Post,
}

impl Rates {
    fn quote(self, session: &GameSession, player: PlayerId, give: ResourceKind, get: ResourceKind, amount: i64) -> Result<Trade, GameError> {
        match self {
            Rates::Town => session.trade_quote(player, give, get, amount),
            Rates::Post => session.post_quote(give, get, amount),
        }
    }

    fn price(self, session: &GameSession, player: PlayerId, give: ResourceKind, get: ResourceKind, wanted: i64) -> Result<i64, GameError> {
        match self {
            Rates::Town => session.trade_price(player, give, get, wanted),
            Rates::Post => session.post_price(give, get, wanted),
        }
    }
}

impl Default for Dialog {
    fn default() -> Self {
        Self { give: ResourceKind::Gold, get: ResourceKind::Timber, lots: 0, dragging: false, rates: Rates::Town }
    }
}

impl Dialog {
    /// A trade at a trading post on the map.
    pub fn at_post() -> Self {
        Self { rates: Rates::Post, ..Self::default() }
    }
}

impl Dialog {
    /// Chooses what is handed over; if it was what was wanted, the two change places.
    pub fn choose_give(&mut self, kind: ResourceKind) {
        if kind == self.get {
            self.get = self.give;
        }
        if kind != self.give {
            self.lots = 0;
        }
        self.give = kind;
    }

    /// Chooses what is wanted; if it was what was offered, the two change places.
    pub fn choose_get(&mut self, kind: ResourceKind) {
        if kind == self.give {
            self.give = self.get;
        }
        if kind != self.get {
            self.lots = 0;
        }
        self.get = kind;
    }
}

/// True when one unit of `get` costs more than one of `give`, so that the slider is best
/// counted in units received.
fn counts_received(session: &GameSession, player: PlayerId, rates: Rates, give: ResourceKind, get: ResourceKind) -> bool {
    rates.price(session, player, give, get, 1).is_ok_and(|price| price > 1)
}

/// How much of `give` the slider's `lots` steps offer. Each step is one unit of whichever
/// side is dearer, so that no step is wasted.
pub fn amount_for(session: &GameSession, player: PlayerId, rates: Rates, give: ResourceKind, get: ResourceKind, lots: i64) -> i64 {
    if lots <= 0 {
        0
    } else if counts_received(session, player, rates, give, get) {
        rates.price(session, player, give, get, lots).unwrap_or(0)
    } else {
        lots
    }
}

fn held(session: &GameSession, player: PlayerId, kind: ResourceKind) -> i64 {
    session.world.player(player).map_or(0, |p| p.resources.get(kind))
}

/// The last step the player can pay for.
pub fn most_lots(session: &GameSession, player: PlayerId, rates: Rates, give: ResourceKind, get: ResourceKind) -> i64 {
    let stock = held(session, player, give);
    if counts_received(session, player, rates, give, get) {
        rates.quote(session, player, give, get, stock).map_or(0, |t| t.received)
    } else {
        stock.max(0)
    }
}

/// What the player did with the dialog this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Open,
    Close,
    Trade { give: ResourceKind, get: ResourceKind, amount: i64 },
}

const W: f32 = 760.0;
const H: f32 = 580.0;

/// A row of the six resources; returns the one clicked.
fn picker(ui: &mut Ui, session: &GameSession, player: PlayerId, chosen: ResourceKind, left: f32, y: f32) -> Option<ResourceKind> {
    let mut clicked = None;
    for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
        let r = ui.rect(left + 26.0 + i as f32 * 119.0, y, 113.0, 88.0);
        ui.row(r);
        if kind == chosen {
            let glow = Color::new(1.0, 0.78, 0.30, 0.24);
            style::round_rect(r, ui.s(6.0), glow, glow);
            style::gold_edge(r, ui.line(2.0));
        } else if ui.hovered(r) {
            style::round_ring(r, ui.s(6.0), ui.line(1.6), style::BRASS, style::BRASS_DARK);
        }
        paint::resource(ui, kind, vec2(r.center().x, r.y + ui.s(31.0)), ui.s(48.0));
        ui.text_centered(resource_name(kind), Rect::new(r.x, r.y + ui.s(52.0), r.w, ui.s(18.0)), TINY, CREAM);
        let stock = held(session, player, kind).to_string();
        ui.text_centered(&stock, Rect::new(r.x, r.y + ui.s(68.0), r.w, ui.s(18.0)), TINY, TAN);
        if ui.take_click(r) {
            clicked = Some(kind);
        }
    }
    clicked
}

/// The slider along `r`: returns the step under the pointer while it is held there.
fn slider(ui: &mut Ui, deal: &mut Dialog, most: i64, r: Rect) {
    let reach = Rect::new(r.x - ui.s(10.0), r.y - ui.s(12.0), r.w + ui.s(20.0), r.h + ui.s(24.0));
    if ui.take_click(reach) {
        deal.dragging = true;
    }
    deal.dragging &= ui.down || is_mouse_button_pressed(MouseButton::Left);
    if deal.dragging && most > 0 {
        let share = ((ui.mouse.x - r.x) / r.w).clamp(0.0, 1.0);
        deal.lots = (f64::from(share) * most as f64).round() as i64;
    }
    ui.row(r);
    let share = if most > 0 { (deal.lots as f64 / most as f64) as f32 } else { 0.0 };
    if share > 0.0 {
        let fill = Rect::new(r.x, r.y, r.w * share.min(1.0), r.h);
        style::round_rect(fill, r.h / 2.0, style::GOLD, style::BRASS_DARK);
    }
    let knob = vec2(r.x + r.w * share.min(1.0), r.center().y);
    draw_circle(knob.x, knob.y, ui.s(13.0), style::OUTLINE);
    draw_circle(knob.x, knob.y, ui.s(11.0), style::BRASS);
    draw_circle(knob.x - ui.s(2.0), knob.y - ui.s(3.0), ui.s(5.0), GOLD);
}

/// One side of the quote: an icon, an amount and its name, centred in `r`.
fn side(ui: &Ui, kind: ResourceKind, amount: i64, label: &str, short: bool, r: Rect) {
    ui.text_centered(label, Rect::new(r.x, r.y + ui.s(4.0), r.w, ui.s(20.0)), TINY, TAN);
    paint::resource(ui, kind, vec2(r.center().x - ui.s(70.0), r.y + ui.s(48.0)), ui.s(48.0));
    let text = format!("{amount} {}", resource_name(kind));
    let colour = if short { BAD } else { CREAM };
    ui.text(&text, r.center().x - ui.s(36.0), r.y + ui.s(56.0), BODY, colour);
}

/// Draws the dialog over the darkened town and reads its controls.
pub fn draw(ui: &mut Ui, session: &GameSession, player: PlayerId, deal: &mut Dialog) -> Outcome {
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));
    let title = if deal.rates == Rates::Post { "Trading post" } else { "Market" };
    ui.title_centered(title, ui.rect(left, top + 20.0, W, 46.0), 40.0, GOLD);
    let markets = session.markets_owned(player);
    let rates = match markets {
        _ if deal.rates == Rates::Post => "A wandering trader: poorer rates than any town market.".to_string(),
        1 => "You own 1 market. Each further market betters your rates.".to_string(),
        2 | 3 => format!("You own {markets} markets. More of them better your rates."),
        n => format!("You own {n} markets: the best rates there are."),
    };
    ui.text_centered(&rates, ui.rect(left, top + 66.0, W, 24.0), TINY, TAN);

    let label = |ui: &Ui, text: &str, y: f32| {
        let at = ui.rect(left + 28.0, y, 0.0, 0.0);
        ui.heading(text, at.x, at.y, BODY, ui.s(300.0));
    };
    label(ui, "You give", top + 116.0);
    if let Some(kind) = picker(ui, session, player, deal.give, left, top + 126.0) {
        deal.choose_give(kind);
    }
    label(ui, "You receive", top + 246.0);
    if let Some(kind) = picker(ui, session, player, deal.get, left, top + 256.0) {
        deal.choose_get(kind);
    }

    let most = most_lots(session, player, deal.rates, deal.give, deal.get);
    deal.lots = deal.lots.clamp(0, most);
    let by = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 10 } else { 1 };
    let y = top + 366.0;
    if ui.button(ui.rect(left + 26.0, y, 46.0, 38.0), "-", deal.lots > 0) {
        deal.lots = (deal.lots - by).max(0);
    }
    slider(ui, deal, most, ui.rect(left + 96.0, y + 13.0, 462.0, 12.0));
    if ui.button(ui.rect(left + 582.0, y, 46.0, 38.0), "+", deal.lots < most) {
        deal.lots = (deal.lots + by).min(most);
    }
    if ui.button(ui.rect(left + 638.0, y, 96.0, 38.0), "Max", most > 0) {
        deal.lots = most;
    }

    // The live quote.
    let amount = amount_for(session, player, deal.rates, deal.give, deal.get, deal.lots);
    let quote = deal.rates.quote(session, player, deal.give, deal.get, amount);
    let page = ui.rect(left + 26.0, top + 420.0, W - 52.0, 76.0);
    ui.row(page);
    let affordable = amount <= held(session, player, deal.give);
    match &quote {
        Ok(trade) => {
            let half = page.w / 2.0;
            side(ui, trade.give, trade.paid, "You pay", !affordable, Rect::new(page.x, page.y, half, page.h));
            side(ui, trade.get, trade.received, "You get", false, Rect::new(page.x + half, page.y, half, page.h));
            ui.title_centered(">", Rect::new(page.x + half - ui.s(20.0), page.y, ui.s(40.0), page.h), 34.0, GOLD);
        }
        Err(_) => {
            let why = if most == 0 {
                format!("You hold too little {} to buy anything.", resource_name(deal.give))
            } else {
                "Slide to choose how much to trade.".to_string()
            };
            ui.text_centered(&why, page, SMALL, TAN);
        }
    }

    let close = ui.button(ui.rect(left + 150.0, top + H - 68.0, 200.0, 44.0), "Close", true);
    let ready = quote.is_ok() && affordable && amount > 0;
    if ui.button(ui.rect(left + 390.0, top + H - 68.0, 220.0, 44.0), "Trade", ready) {
        return Outcome::Trade { give: deal.give, get: deal.get, amount };
    }
    if close || is_key_pressed(KeyCode::Escape) {
        Outcome::Close
    } else {
        Outcome::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_content::{BuildingEffect, Content};
    use realm_core::Controller;
    use realm_game::{MapSize, NewGame, PlayerSetup};
    use ResourceKind::{Gold, Timber};

    fn with_market() -> (GameSession, PlayerId) {
        let content = Content::load_embedded().unwrap();
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = [("A", 0, Controller::Human), ("B", 1, Controller::Computer)]
            .map(|(name, i, controller)| PlayerSetup { name: name.into(), faction: f[i].clone(), controller })
            .to_vec();
        let mut s = GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap();
        let me = s.world.current_player;
        let market = s.content.buildings.iter().find(|b| b.effect == BuildingEffect::Market).unwrap().id.clone();
        s.towns.iter_mut().find(|t| t.owner == Some(me)).unwrap().built.push(market);
        (s, me)
    }

    fn hold(s: &mut GameSession, me: PlayerId, kind: ResourceKind, amount: i64) {
        *s.world.player_mut(me).unwrap().resources.get_mut(kind) = amount;
    }

    #[test]
    fn the_slider_counts_whichever_side_is_dearer() {
        let (s, me) = with_market();
        // Timber costs many gold: one step buys one timber.
        let one = amount_for(&s, me, Rates::Town, Gold, Timber, 1);
        assert!(one > 1);
        assert_eq!(s.trade_quote(me, Gold, Timber, one).unwrap().received, 1);
        assert_eq!(amount_for(&s, me, Rates::Town, Gold, Timber, 3), s.trade_price(me, Gold, Timber, 3).unwrap());
        // Selling timber: one step offers one timber.
        assert_eq!(amount_for(&s, me, Rates::Town, Timber, Gold, 4), 4);
        assert_eq!(amount_for(&s, me, Rates::Town, Gold, Timber, 0), 0);
    }

    #[test]
    fn the_largest_step_is_the_most_the_player_can_pay_for() {
        let (mut s, me) = with_market();
        hold(&mut s, me, Gold, 2000);
        let most = most_lots(&s, me, Rates::Town, Gold, Timber);
        assert!(most >= 1);
        assert!(amount_for(&s, me, Rates::Town, Gold, Timber, most) <= 2000);
        assert!(amount_for(&s, me, Rates::Town, Gold, Timber, most + 1) > 2000);
        hold(&mut s, me, Timber, 6);
        assert_eq!(most_lots(&s, me, Rates::Town, Timber, Gold), 6);
        hold(&mut s, me, Gold, 1);
        assert_eq!(most_lots(&s, me, Rates::Town, Gold, Timber), 0);
    }

    #[test]
    fn picking_the_resource_already_on_the_other_side_swaps_them() {
        let mut deal = Dialog { lots: 5, ..Dialog::default() };
        deal.choose_give(Timber);
        assert_eq!((deal.give, deal.get, deal.lots), (Timber, Gold, 0));
        deal.choose_get(Timber);
        assert_eq!((deal.give, deal.get), (Gold, Timber));
    }
}
