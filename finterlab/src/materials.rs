//! Ingredient counters indexed by the oriented palette. No inventory prediction.
use super::{Blueprint, Mark, Pos, View, base, blueprint, prop, requirement};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Material {
    pub id: String,
    pub total: usize,
    pub placed: usize,
    // Consumables still needed. A piece to turn or reduce remains unfinished
    // but is already on site, so it doesn't go on the shopping list.
    pub need: usize,
    pub have: Option<usize>,
}

impl Material {
    pub fn pending(&self) -> usize { self.total - self.placed }
    pub fn missing(&self) -> Option<usize> { self.have.map(|n| self.need.saturating_sub(n)) }
}

#[derive(Clone, Copy)]
enum Recipe {
    Skip,
    Item(usize, usize),
    Plant { pot: usize, plant: usize },
}

impl Recipe {
    fn read(state: &str, mut index: impl FnMut(String) -> usize) -> Self {
        if let Some(plant) = base(state).strip_prefix("minecraft:potted_") {
            let item = match plant {
                "azalea_bush" => "azalea",
                "flowering_azalea_bush" => "flowering_azalea",
                _ => plant,
            };
            return Self::Plant {
                pot: index("minecraft:flower_pot".into()),
                plant: index(format!("minecraft:{item}")),
            };
        }
        let (id, units) = requirement(state);
        if units == 0 { Self::Skip } else { Self::Item(index(id), units) }
    }

    // Contribution of one cell: total units, correctly installed, to supply.
    fn apply(self, mark: Mark, mut add: impl FnMut(usize, usize, usize, usize)) {
        match self {
            Self::Skip => {}
            Self::Plant { pot, plant } => {
                let p = usize::from(matches!(mark, Mark::PotOnly | Mark::Done));
                let f = usize::from(mark == Mark::Done);
                add(pot, 1, p, 1-p);
                add(plant, 1, f, 1-f);
            }
            Self::Item(i, units) => {
                let (placed, need) = match mark {
                    Mark::Done => (units, 0),
                    Mark::Excess | Mark::Reorient | Mark::Reconnect => (0, 0),
                    m if m.partial() > 0 => {
                        let n = m.partial().min(units);
                        (units-n, n)
                    }
                    _ => (0, units),
                };
                add(i, units, placed, need);
            }
        }
    }
}

// Attribute a multi-cell object to its foot/lower cell, including in layer mode.
#[derive(Clone, Copy)]
struct Pair { offset: Pos, secondary: bool }

impl Pair {
    fn read(state: &str) -> Option<Self> {
        if base(state).ends_with("_door") {
            return match prop(state, "half")? {
                "lower" => Some(Self { offset: [0,1,0], secondary: false }),
                "upper" => Some(Self { offset: [0,-1,0], secondary: true }),
                _ => None,
            };
        }
        if !base(state).ends_with("_bed") { return None; }
        let secondary = prop(state, "part")? == "head";
        let n = if secondary { -1 } else { 1 };
        let offset = match prop(state, "facing")? {
            "north" => [0,0,-n], "south" => [0,0,n],
            "west" => [-n,0,0], "east" => [n,0,0], _ => return None,
        };
        Some(Self { offset, secondary })
    }
}

fn paired(primary: Mark, other: Mark) -> Mark {
    if primary == Mark::Done && other != Mark::Done { Mark::Reorient } else { primary }
}

pub struct Ledger {
    recipes: Vec<(Recipe, Option<Pair>)>,
    pub all: Vec<Material>,
    pub layer: Option<(i32, Vec<Material>)>,
    pub dirty: BTreeSet<usize>,
}

impl Ledger {
    pub(super) fn new(palette: &[String], counts: &[usize]) -> Self {
        let mut ids = HashMap::new();
        let mut all = Vec::new();
        let recipes = palette.iter().zip(counts).map(|(state, &n)| {
            let recipe = Recipe::read(state, |id| *ids.entry(id.clone()).or_insert_with(|| {
                all.push(Material { id, ..Default::default() });
                all.len()-1
            }));
            recipe.apply(Mark::Unknown, |i, units, _, _| {
                all[i].total += n * units;
                all[i].need += n * units;
            });
            (recipe, Pair::read(state))
        }).collect();
        Self { recipes, all, layer: None, dirty: BTreeSet::new() }
    }

    fn partner(&self, clip: &Blueprint, marks: &[Mark], pos: Pos, k: usize)
        -> Option<(Pair, usize, i32, Mark)> {
        let pair = self.recipes[k].1?;
        let p = std::array::from_fn(|a| pos[a]+pair.offset[a]);
        if (0..3).any(|a| !(0..clip.span[a]).contains(&p[a])) { return None; }
        let j = blueprint::index(clip.span, p);
        if marks[j] == Mark::Outside { return None; }
        let other = clip.data[j] as usize - 1;
        let back = self.recipes[other].1?;
        (pair.secondary != back.secondary && pair.offset == back.offset.map(|n| -n)
            && base(&clip.palette[k]) == base(&clip.palette[other]))
            .then_some((pair, other, p[1], marks[j]))
    }

    // Build at most one layer from cached marks, on demand. Keep stable row
    // indices for both scopes so the same inventory delta patches both.
    pub fn select_layer(&mut self, view: &View) {
        let Some(y) = view.layer else { self.layer = None; return };
        if self.layer.as_ref().is_some_and(|l| l.0 == y) { return; }
        let mut rows: Vec<_> = self.all.iter().map(|m| Material {
            id: m.id.clone(), ..Default::default()
        }).collect();
        for i in view.range() {
            let mut mark = view.marks[i];
            if mark == Mark::Outside { continue; }
            let k = view.clip.data[i] as usize - 1;
            if self.recipes[k].1.is_some()
                && let Some((_, _, _, other)) = self.partner(&view.clip, &view.marks,
                    blueprint::local(view.clip.span, i), k) {
                mark = paired(mark, other);
            }
            self.recipes[k].0.apply(mark, |idx, units, placed, need| {
                let m = &mut rows[idx];
                m.total += units;
                m.placed += placed;
                m.need += need;
            });
        }
        self.layer = Some((y, rows));
    }

    pub(super) fn observe(&mut self, clip: &Blueprint, marks: &[Mark], i: usize,
                          pos: Pos, k: usize, next: Mark) {
        let (recipe, y, old, new) = match self.partner(clip, marks, pos, k) {
            Some((pair, anchor, y, primary)) if pair.secondary =>
                (self.recipes[anchor].0, y, paired(primary, marks[i]), paired(primary, next)),
            Some((_, _, _, other)) =>
                (self.recipes[k].0, pos[1], paired(marks[i], other), paired(next, other)),
            None => (self.recipes[k].0, pos[1], marks[i], next),
        };
        if old == new { return; }
        // Each recipe has at most two distinct ingredients.
        let mut before = [(0,0);2];
        let mut n = 0;
        recipe.apply(old, |_, _, placed, need| {
            before[n] = (placed, need);
            n += 1;
        });
        let mut before = before.into_iter();
        recipe.apply(new, |idx, _, placed, need| {
            let Some((p, r)) = before.next() else { return };
            if (p,r) == (placed,need) { return; }
            let patch = |m: &mut Material| {
                m.placed = m.placed - p + placed;
                m.need = m.need - r + need;
            };
            patch(&mut self.all[idx]);
            if let Some((_, rows)) = self.layer.as_mut().filter(|l| l.0 == y) {
                patch(&mut rows[idx]);
            }
            self.dirty.insert(idx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survival::{Guide, compare};

    #[test]
    fn stability_reusable_slabs_and_chests_stay_pending_without_extra_purchase() {
        for (expected, actual) in [
            ("minecraft:chest[type=left]", "minecraft:chest[type=single]"),
            ("minecraft:chest[type=single]", "minecraft:chest[type=right]"),
            ("minecraft:oak_slab[type=bottom]", "minecraft:oak_slab[type=double]"),
        ] {
            let recipe = Recipe::read(expected, |_| 0);
            let mut counts = vec![];
            for state in [actual, "minecraft:air", expected] {
                recipe.apply(compare(expected,state), |_,_,placed,need| counts.push((placed,need)));
            }
            assert_eq!(counts, [(0,0),(0,1),(1,0)], "{expected}");
        }
    }

    #[test]
    fn smart_materials_variants_and_observed_progress() {
        let clip = crate::format::decode(include_bytes!("../../ci/plan/FinterLab-Test.schem"), false).unwrap();
        let mut g = Guide::new(clip.into(), [0;3], (-64,384)).unwrap();
        let find = |id: &str| g.stock.all.iter().position(|m| m.id==id).unwrap();
        let (logs, stairs, slabs) = (find("minecraft:oak_log"),find("minecraft:oak_stairs"),find("minecraft:oak_slab"));
        assert_eq!([logs,stairs,slabs].map(|i| g.stock.all[i].total), [3,2,2]);
        assert_eq!(g.stock.all.iter().map(|m| m.total).sum::<usize>(),16);
        g.change(1);
        g.stock.select_layer(&g.view);
        let layer = |g: &Guide| g.stock.layer.as_ref().unwrap().1.iter().map(|m|m.placed).sum::<usize>();
        g.scan(|_,s| compare(s,s));
        assert_eq!(layer(&g),12);
        assert!(g.stock.all.iter().all(|m| m.need==0 && m.pending()==0));
        g.stock.dirty.clear();
        g.scan(|_,s| if s.contains("axis=x") {compare(s,"minecraft:oak_log[axis=y]")} else {Mark::Done});
        assert_eq!(g.stock.dirty,BTreeSet::from([logs]));
        assert_eq!((g.stock.all[logs].placed,g.stock.all[logs].need),(2,0));
        g.scan(|_,s| if s.contains("axis=x") {Mark::Missing} else {Mark::Done});
        assert_eq!((g.stock.all[logs].pending(),g.stock.all[logs].need),(1,1));
        g.scan(|_,_| Mark::Done);
        assert_eq!(g.stock.all[logs].placed,3);
        g.change(1);
        g.stock.select_layer(&g.view);
        assert_eq!(layer(&g),4);
        g.scan(|_,_| Mark::Missing);
        assert_eq!(layer(&g),0);
    }

    #[test]
    fn smart_materials_partial_and_multipart_costs() {
        let slab = "minecraft:oak_slab[type=double]";
        let mut amounts = vec![];
        Recipe::read(slab, |_| 0).apply(compare(slab,"minecraft:oak_slab[type=top]"),
            |_,total,placed,need| amounts.push((total,placed,need)));
        assert_eq!(amounts,[(2,1,1)]);
        for id in ["minecraft:chest[type=single]", "minecraft:chest[type=left]", "minecraft:chest[type=right]"] {
            assert_eq!(requirement(id),("minecraft:chest".into(),1));
        }
        assert_eq!(paired(Mark::Done,Mark::Missing),Mark::Reorient);
        assert_eq!(paired(Mark::Done,Mark::Done),Mark::Done);
        assert_eq!(paired(Mark::Missing,Mark::Done),Mark::Missing);
    }
}
