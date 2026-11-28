//! Sieges of towns with stone fortifications.
//!
//! A siege field has a wall line down column [`WALL_COLUMN`], one hex per segment, in front
//! of the defender. Its middle hex is the gate: defenders walk through it while it stands,
//! attackers cannot. Wall segments and the gate have hit points; once a segment is down its
//! hex is rubble that anyone may cross.
//!
//! By fortification level:
//! 1. walls and gate;
//! 2. a keep, a central arrow tower behind the gate;
//! 3. two more towers on the ends of the wall line, and a moat along the outer face of the
//!    wall (the hex in front of the gate is a causeway). Entering the moat ends a walking
//!    stack's move, and a stack standing in it has [`MOAT_DEFENSE_PENALTY`] less defense.
//!
//! The attacker brings a catapult, fixed at the back of the field. At the end of every round
//! the catapult hurls a stone at a wall segment (the gate only once every wall is down) and
//! every tower shoots the most dangerous attacking stack. The garrison mans the towers: a
//! shot's damage is a share of the defending creatures' hit points when the siege begins
//! ([`KEEP_SHOT`], [`CORNER_SHOT`]), so the towers matter as much to a small town as to a
//! great one. Towers and the catapult cannot be hurt. Attacking creatures may also batter a
//! segment or the gate from an adjacent hex.
//! An attacker's shot that crosses a standing segment or a tower does half damage.
//! The catapult misses 20% of the time and one hit in five is heavy (2 damage); the
//! attacking hero's Siegecraft lowers the misses, raises the heavy hits, adds a second stone
//! each round at Master, and makes its creatures' battering hit harder (see
//! [`realm_core::SIEGE_MISS_PERCENT`] and the tables beside it).
//! All rolls use the battle's seeded generator.

pub(crate) mod ai;

use crate::actions::{Action, ActionError};
use crate::event::BattleEvent;
use crate::field::{from_offset, to_offset, CLEARED_FOR_WALLS, HEIGHT};
use crate::state::{Battle, BattleStack, Side, StackId};
use rand::Rng;
use realm_core::{
    Hex, SkillKind, SIEGE_BATTER_BONUS, SIEGE_HEAVY_PERCENT, SIEGE_MISS_PERCENT, SIEGE_STONES,
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// Column the siege wall runs down.
pub const WALL_COLUMN: i32 = 11;
/// Row of the gate, in the middle of the wall.
pub const GATE_ROW: i32 = 5;
/// Defense lost while standing in the moat.
pub const MOAT_DEFENSE_PENALTY: i32 = 3;
/// Highest fortification level; higher levels are treated as this one.
pub const MAX_LEVEL: u8 = 3;
/// Damage of a keep's shot, in thousandths of the garrison's hit points: (least, most).
/// Tuned so that an attacker 1.5, 2 and 2.5 times as strong mostly takes a town of level 1,
/// 2 and 3 (see `crates/game/tests/siege_balance.rs`).
pub const KEEP_SHOT: (u64, u64) = (25, 50);
/// Damage of a corner tower's shot, in thousandths of the garrison's hit points.
pub const CORNER_SHOT: (u64, u64) = (12, 25);

/// What a segment of the wall line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SegmentKind {
    Wall,
    /// Defenders may pass while it stands.
    Gate,
}

/// One hex of the wall line that can be knocked down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub kind: SegmentKind,
    pub hex: Hex,
    pub hp: u32,
    pub max_hp: u32,
}

impl Segment {
    /// False once it is rubble.
    pub fn standing(&self) -> bool {
        self.hp > 0
    }
}

/// An arrow tower: a fixed defender that shoots every round and cannot be hurt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tower {
    pub hex: Hex,
    /// Damage of one shot, rolled evenly in this range.
    pub damage: (u32, u32),
    /// The big central tower behind the gate.
    pub keep: bool,
}

/// The fortifications of a besieged town.
#[derive(Clone, Debug)]
pub struct Siege {
    level: u8,
    pub(crate) segments: Vec<Segment>,
    towers: Vec<Tower>,
    moat: Vec<Hex>,
    catapult: Hex,
}

impl Siege {
    /// The fortifications of a town of `level` (1..=[`MAX_LEVEL`]) held by a garrison of
    /// `garrison_hp` hit points in all, which sets the towers' damage.
    pub fn new(level: u8, garrison_hp: u64) -> Siege {
        let shot = |(least, most): (u64, u64)| {
            let at = |share: u64| u32::try_from((garrison_hp * share / 1000).max(1)).unwrap_or(u32::MAX);
            (at(least), at(most).max(at(least)))
        };
        let level = level.clamp(1, MAX_LEVEL);
        let corner_towers = level >= 3;
        let mut segments = Vec::new();
        let mut towers = Vec::new();
        if level >= 2 {
            towers.push(Tower { hex: from_offset(WALL_COLUMN + 3, GATE_ROW), damage: shot(KEEP_SHOT), keep: true });
        }
        for row in 0..HEIGHT {
            let hex = from_offset(WALL_COLUMN, row);
            if corner_towers && (row == 0 || row == HEIGHT - 1) {
                towers.push(Tower { hex, damage: shot(CORNER_SHOT), keep: false });
                continue;
            }
            let (kind, hp) = if row == GATE_ROW {
                (SegmentKind::Gate, 4 + 2 * u32::from(level))
            } else {
                (SegmentKind::Wall, 3 + u32::from(level))
            };
            segments.push(Segment { kind, hex, hp, max_hp: hp });
        }
        let moat = if level >= 3 {
            (0..HEIGHT)
                .filter(|&row| row != GATE_ROW)
                .map(|row| from_offset(WALL_COLUMN - 1, row))
                .collect()
        } else {
            Vec::new()
        };
        Siege { level, segments, towers, moat, catapult: from_offset(0, GATE_ROW) }
    }

    /// Fortification level, 1..=[`MAX_LEVEL`].
    pub fn level(&self) -> u8 {
        self.level
    }

    /// The wall line's segments, gate included, top to bottom; indexes are stable.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Arrow towers; indexes are stable.
    pub fn towers(&self) -> &[Tower] {
        &self.towers
    }

    /// Moat hexes; empty below level 3.
    pub fn moat(&self) -> &[Hex] {
        &self.moat
    }

    /// Where the attacker's catapult stands.
    pub fn catapult(&self) -> Hex {
        self.catapult
    }

    /// Index of the segment on `hex`, standing or not.
    pub fn segment_at(&self, hex: Hex) -> Option<usize> {
        self.segments.iter().position(|s| s.hex == hex)
    }

    /// Index of the gate segment.
    pub fn gate(&self) -> Option<usize> {
        self.segments.iter().position(|s| s.kind == SegmentKind::Gate)
    }

    /// True once any segment, gate included, is rubble.
    pub fn breached(&self) -> bool {
        self.segments.iter().any(|s| !s.standing())
    }

    /// True if a stack of `side` may stand on `hex` as far as the fortifications go.
    pub fn passable(&self, side: Side, hex: Hex) -> bool {
        if hex == self.catapult || self.towers.iter().any(|t| t.hex == hex) {
            return false;
        }
        match self.segments.iter().find(|s| s.hex == hex) {
            Some(s) if s.standing() => s.kind == SegmentKind::Gate && side == Side::Defender,
            _ => true,
        }
    }

    /// True if a shot along this hex blocks the view: a standing segment or a tower.
    fn blocks_shot(&self, hex: Hex) -> bool {
        self.towers.iter().any(|t| t.hex == hex)
            || self.segments.iter().any(|s| s.hex == hex && s.standing())
    }

    /// True if `hex` is on or behind the wall line: where defenders hold.
    pub fn inside(hex: Hex) -> bool {
        to_offset(hex).0 >= WALL_COLUMN
    }
}

/// The hexes on the straight line between two hexes, both ends included.
fn line(a: Hex, b: Hex) -> Vec<Hex> {
    let n = a.distance(b);
    if n == 0 {
        return vec![a];
    }
    // Nudged off the exact edges so that ties round the same way every time.
    let (aq, ar) = (f64::from(a.q) + 1e-6, f64::from(a.r) + 2e-6);
    let (bq, br) = (f64::from(b.q) + 1e-6, f64::from(b.r) + 2e-6);
    (0..=n)
        .map(|i| {
            let t = f64::from(i) / f64::from(n);
            cube_round(aq + (bq - aq) * t, ar + (br - ar) * t)
        })
        .collect()
}

fn cube_round(q: f64, r: f64) -> Hex {
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    Hex::new(rq as i32, rr as i32)
}

/// How hard one blow of `stack` hits masonry: 1, 2 for a strong stack, 3 for a mighty one.
pub(crate) fn batter_damage(stack: &BattleStack) -> u32 {
    let average = i64::from(stack.stats.damage_min) + i64::from(stack.stats.damage_max);
    let power = i64::from(stack.count) * average / 2;
    1 + u32::from(power >= 60) + u32::from(power >= 200)
}

impl Battle {
    /// Turns the battle into a siege of a town with fortification `level` (1..=3; 0 changes
    /// nothing). The towers' damage follows the defending creatures' hit points as they are
    /// now. Replaces a fort's plain wall, keeping its defense bonus. Call before the
    /// first action.
    pub fn with_siege(mut self, level: u8) -> Battle {
        if level == 0 {
            return self;
        }
        let walls = std::mem::take(&mut self.walls);
        self.obstacles
            .retain(|h| !walls.contains(h) && to_offset(*h).0 < CLEARED_FOR_WALLS);
        let garrison_hp = self
            .creatures(Side::Defender)
            .map(|s| u64::try_from(s.total_hp()).unwrap_or(0))
            .sum();
        self.siege = Some(Siege::new(level, garrison_hp));
        self
    }

    /// The fortifications, in a siege.
    pub fn siege(&self) -> Option<&Siege> {
        self.siege.as_ref()
    }

    /// The fortifications allow a stack of `side` on `hex`.
    pub(crate) fn siege_allows(&self, side: Side, hex: Hex) -> bool {
        self.siege.as_ref().is_none_or(|s| s.passable(side, hex))
    }

    /// True if any hex of the stack at `front` is in the moat.
    pub(crate) fn in_moat(&self, stack: &BattleStack, front: Hex) -> bool {
        self.siege
            .as_ref()
            .is_some_and(|s| stack.footprint_at(front).any(|h| s.moat.contains(&h)))
    }

    /// Defense the moat takes from `stack` where it stands.
    pub fn moat_penalty(&self, stack: &BattleStack) -> i32 {
        if self.in_moat(stack, stack.position) {
            MOAT_DEFENSE_PENALTY
        } else {
            0
        }
    }

    /// True if an attacker's shot at `target` crosses a standing segment or a tower.
    pub(crate) fn shot_crosses_wall(&self, shooter: &BattleStack, target: &BattleStack) -> bool {
        let Some(siege) = &self.siege else {
            return false;
        };
        if shooter.side != Side::Attacker {
            return false;
        }
        let path = line(shooter.position, target.position);
        path[1..path.len().saturating_sub(1)]
            .iter()
            .any(|&h| siege.blocks_shot(h))
    }

    /// `Batter` actions for the active stack: every standing segment it could strike.
    pub(crate) fn legal_batters(&self, stack: &BattleStack, reachable: &[Hex]) -> Vec<Action> {
        let Some(siege) = &self.siege else {
            return Vec::new();
        };
        if stack.side != Side::Attacker {
            return Vec::new();
        }
        let mut actions = Vec::new();
        for (index, segment) in siege.segments.iter().enumerate() {
            if !segment.standing() {
                continue;
            }
            for &from in std::iter::once(&stack.position).chain(reachable) {
                if touches(stack, from, segment.hex) {
                    actions.push(Action::Batter { segment: index, from });
                }
            }
        }
        actions
    }

    /// Moves the active stack to `from` and strikes the segment.
    pub(crate) fn batter(
        &mut self,
        id: StackId,
        segment: usize,
        from: Hex,
        events: &mut Vec<BattleEvent>,
    ) -> Result<(), ActionError> {
        let stack = &self.stacks[id.0];
        let target = self
            .siege
            .as_ref()
            .and_then(|s| s.segments.get(segment))
            .filter(|s| s.standing() && stack.side == Side::Attacker)
            .ok_or(ActionError::BadTarget)?
            .hex;
        if from != stack.position && !self.reachable(id).contains(&from) {
            return Err(ActionError::Unreachable);
        }
        if !touches(stack, from, target) {
            return Err(ActionError::NotAdjacent);
        }
        let rank = usize::from(self.skill_rank(stack.side, SkillKind::Siegecraft).min(3));
        let damage = batter_damage(stack) + SIEGE_BATTER_BONUS[rank];
        if from != stack.position {
            self.move_stack(id, from, events);
        }
        let dealt = self.hit_segment(segment, damage);
        events.push(BattleEvent::Battered { stack: id, segment, damage: dealt });
        self.report_breach(segment, events);
        Ok(())
    }

    /// Takes up to `damage` hit points from a segment; returns what it lost.
    fn hit_segment(&mut self, segment: usize, damage: u32) -> u32 {
        let Some(s) = self.siege.as_mut().and_then(|s| s.segments.get_mut(segment)) else {
            return 0;
        };
        let dealt = damage.min(s.hp);
        s.hp -= dealt;
        dealt
    }

    fn report_breach(&self, segment: usize, events: &mut Vec<BattleEvent>) {
        let down = self
            .siege
            .as_ref()
            .and_then(|s| s.segments.get(segment))
            .is_some_and(|s| !s.standing());
        if down {
            events.push(BattleEvent::Breached { segment });
        }
    }

    /// The segment the catapult aims at: the weakest standing wall beside the gate, the gate
    /// only once every wall is down.
    fn catapult_aim(&self) -> Option<usize> {
        self.siege
            .as_ref()?
            .segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.standing())
            .min_by_key(|(i, s)| {
                (
                    s.kind == SegmentKind::Gate,
                    s.hp,
                    (to_offset(s.hex).1 - GATE_ROW).abs(),
                    *i,
                )
            })
            .map(|(i, _)| i)
    }

    /// The catapult and the towers at the end of a round. May end the battle.
    pub(crate) fn siege_volley(&mut self, events: &mut Vec<BattleEvent>) {
        let Some(siege) = &self.siege else {
            return;
        };
        // The catapult works on the wall, keeping at the weakest segment beside the gate.
        let aim = self.catapult_aim();
        let towers = siege.towers.clone();
        let rank = usize::from(self.skill_rank(Side::Attacker, SkillKind::Siegecraft).min(3));
        let (miss, heavy) = (SIEGE_MISS_PERCENT[rank], SIEGE_HEAVY_PERCENT[rank]);
        if let Some(first) = aim {
            for stone in 0..SIEGE_STONES[rank] {
                // A second stone goes for whatever stands weakest after the first.
                let segment = if stone == 0 { Some(first) } else { self.catapult_aim() };
                let Some(segment) = segment else { break };
                let roll = self.rng.gen_range(0..100);
                let damage = if roll < miss {
                    0
                } else if roll >= 100 - heavy {
                    2
                } else {
                    1
                };
                let dealt = self.hit_segment(segment, damage);
                events.push(BattleEvent::CatapultFired { segment, damage: dealt });
                self.report_breach(segment, events);
            }
        }
        for (tower, t) in towers.iter().enumerate() {
            let target = self
                .living(Side::Attacker)
                // Towers shoot at creatures; machines are left to the defenders.
                .filter(|s| !s.is_machine())
                .max_by_key(|s| (s.stats.tier, s.total_hp(), Reverse(s.id)))
                .map(|s| s.id);
            let Some(target) = target else {
                break;
            };
            let damage = self.rng.gen_range(t.damage.0..=t.damage.1);
            events.push(BattleEvent::TowerShot { tower, target });
            self.hurt(target, u64::from(damage), events);
        }
        self.check_elimination(Side::Defender, events);
    }
}

/// True if a stack standing at `front` is next to `hex`.
pub(crate) fn touches(stack: &BattleStack, front: Hex, hex: Hex) -> bool {
    stack.footprint_at(front).any(|h| h.distance(hex) == 1)
}
