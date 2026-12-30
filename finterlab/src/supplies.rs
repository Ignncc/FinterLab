//! Client adapter for the material ledger. Host calls stay outside the state lock.
use crate::{FinterLab, shelf::{Click, LayerSupplies, Panel}, special, survival::Material};
use mod_api::{ClientHost, ConfigPath, DrawContext, Identifier, ItemKey, ItemStack, Scene, SceneBlock, SceneView};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, fmt::Write, sync::{Arc, OnceLock}};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Filter { #[default] All, Missing, Pending, Enough, Complete }
impl Filter {
    pub fn next(self) -> Self {
        match self { Self::All => Self::Missing, Self::Missing => Self::Pending, Self::Pending => Self::Enough, Self::Enough => Self::Complete, Self::Complete => Self::All }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order { Missing, #[default] Name, Total, Reverse, Pending }
impl Order {
    pub fn next(self) -> Self {
        match self { Self::Missing => Self::Name, Self::Name => Self::Reverse, Self::Reverse => Self::Pending, Self::Pending => Self::Total, Self::Total => Self::Missing }
    }
}

struct Icon {
    name: String,
    stack: Option<ItemStack>,
    limit: Option<usize>,
    manual: bool,
    fallback: OnceLock<Box<(Scene, special::Chests)>>,
}

#[derive(Default)]
pub struct Catalog {
    items: HashMap<String, Icon>,
    by_key: HashMap<ItemKey, usize>,
    ready: bool,
}

impl Catalog {
    fn read(host: &dyn ClientHost, rows: &[Material]) -> Self {
        let mut result = Self::default();
        for (i, row) in rows.iter().enumerate().filter(|(_, m)| m.total > 0) {
            let id = &row.id;
            let key = Identifier::parse(id).ok().and_then(|name| host.item_key(&name));
            let limit = key.and_then(|k| host.max_stack_size(k)).filter(|&n| n>0).map(|n| n as usize);
            let translation = id.replace([':', '/'], ".");
            let name = host.translate(&format!("item.{translation}"))
                .or_else(|| host.translate(&format!("block.{translation}")))
                .unwrap_or_else(|| id.trim_start_matches("minecraft:").replace('_', " "));
            // An item registry entry alone does not imply Survival obtainability.
            let manual = key.is_none() || matches!(id.as_str(),
                "minecraft:bedrock" | "minecraft:barrier" | "minecraft:light" |
                "minecraft:command_block" | "minecraft:chain_command_block" |
                "minecraft:repeating_command_block" | "minecraft:structure_block" |
                "minecraft:structure_void" | "minecraft:jigsaw" | "minecraft:end_portal_frame" |
                "minecraft:spawner" | "minecraft:trial_spawner" | "minecraft:vault" |
                "minecraft:budding_amethyst" | "minecraft:reinforced_deepslate" | "minecraft:debug_stick");
            if let Some(k) = key.filter(|_| !manual) { result.by_key.insert(k, i); }
            result.items.insert(id.clone(), Icon {
                name, stack: key.map(ItemStack::of), limit, manual, fallback: OnceLock::new(),
            });
        }
        result.ready = true;
        result
    }

    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.items.get(id).map_or(id, |v| &v.name)
    }

    pub fn manual(&self, id: &str) -> bool {
        self.items.get(id).is_some_and(|v| v.manual)
    }

    pub fn limit(&self, id: &str) -> Option<usize> {
        self.items.get(id)?.limit
    }

    pub fn draw(&self, host: &dyn ClientHost, id: &str, draw: &mut dyn DrawContext,
                [x,y]: [f32;2], size: f32) -> bool {
        let Some(icon) = self.items.get(id) else { return false };
        if icon.stack.as_ref().is_some_and(|s| draw.item_stack(s, [x,y], size)) { return true; }
        let (scene, chests) = icon.fallback.get_or_init(|| {
            let mut chests = special::Chests::default();
            special::miniature(&mut chests.faces, [0;3], id);
            let blocks = host.block_state_id(id).map(|s| SceneBlock::new([0;3], s, None));
            Box::new((Scene::new(blocks.into_iter().collect()), chests))
        }).as_ref();
        let bounds = [x,y,x+size,y+size];
        let view = SceneView::new([0.5;3], 35., 28., size*0.60);
        chests.draw(draw, bounds, scene, view) ||
            (!scene.blocks.is_empty() && draw.draw_scene(bounds, scene, view).is_ok())
    }
}

// Only the shopping deficit is converted. Unknown registry limits stay unknown.
fn quantity(n: usize, limit: Option<usize>) -> String {
    match limit.filter(|&s|s>0) {
        Some(size)=>format!("{} + {}",n/size,n%size),
        None=>"–".into(),
    }
}

type Bag = BTreeMap<usize, usize>;

fn count_slots(slots: impl ExactSizeIterator<Item=Option<(usize,usize)>>) -> Option<Bag> {
    if slots.len()!=36 { return None; }
    let mut bag = Bag::new();
    for (i, n) in slots.flatten() {
        let count = bag.entry(i).or_default();
        *count = count.checked_add(n)?;
    }
    Some(bag)
}

impl Panel {
    pub fn quantity(&self, id: &str, n: Option<usize>) -> String {
        n.map_or_else(|| "–".into(), |n| quantity(n, self.icons.limit(id)))
    }

    fn matches_material(&self, m: &Material, needle: &str) -> bool {
        m.total>0 && match self.mat_filter {
            Filter::All => true,
            Filter::Missing => m.missing().is_some_and(|n| n>0),
            Filter::Pending => m.pending()>0,
            Filter::Enough => m.pending()>0 && m.missing()==Some(0),
            Filter::Complete => m.pending()==0,
        } && (needle.is_empty() || m.id.contains(needle) ||
            self.icons.name(&m.id).to_lowercase().replace(' ', "_").contains(needle))
    }

    fn sort_materials(&self, rows: &[Material], a: usize, b: usize) -> std::cmp::Ordering {
        let (x, y) = (&rows[a], &rows[b]);
        match self.mat_sort {
            Order::Name => std::cmp::Ordering::Equal,
            Order::Pending => y.pending().cmp(&x.pending()),
            Order::Reverse => self.icons.name(&y.id).cmp(self.icons.name(&x.id)),
            Order::Total => y.total.cmp(&x.total),
            Order::Missing => y.missing().cmp(&x.missing()),
        }.then_with(|| self.icons.name(&x.id).cmp(self.icons.name(&y.id))).then(a.cmp(&b))
    }

    pub fn filter_materials(&mut self) {
        self.mat_offset = 0;
        self.index_materials(None);
    }

    fn index_materials(&mut self, changed: Option<&BTreeSet<usize>>) {
        let mut index = self.mat_indices.take().unwrap_or_default();
        let v = Arc::make_mut(&mut index);
        let rows = self.material_rows().0;
        let needle = self.mat_query.trim().to_lowercase().replace(' ', "_");
        let cmp = |&a: &usize, &b: &usize| self.sort_materials(rows, a, b);
        if let Some(changed) = changed {
            // The untouched subsequence is already sorted. Merge the batch once.
            v.retain(|i| !changed.contains(i));
            let mut add = changed.iter().copied().filter(|&i| self.matches_material(&rows[i], &needle));
            if let Some(first) = add.next() {
                if let Some(second) = add.next() {
                    v.extend([first,second]);
                    v.extend(add);
                    v.sort_by(cmp);
                } else {
                    v.insert(v.partition_point(|i| cmp(i,&first).is_lt()), first);
                }
            }
        } else {
            v.clear();
            v.extend((0..rows.len()).filter(|&i| self.matches_material(&rows[i], &needle)));
            v.sort_unstable_by(cmp);
        }
        let step = self.rows.max(1);
        self.mat_offset = self.mat_offset.min(v.len().saturating_sub(1)/step*step);
        self.mat_indices = Some(index);
    }

    fn update_bag(&mut self, next: Option<Bag>, changed: &mut BTreeSet<usize>) {
        if self.bag.as_deref() == next.as_ref() { return; }
        if let (Some(old), Some(new)) = (&self.bag, &next) {
            changed.extend(old.keys().chain(new.keys()).filter(|i| old.get(i)!=new.get(i)).copied());
        } else {
            changed.extend(self.icons.by_key.values().copied());
        }
        self.bag = next.map(Arc::new);
    }

    fn apply_counts(&mut self, changed: &BTreeSet<usize>) {
        for &i in changed {
            let m = &mut Arc::make_mut(&mut self.supplies)[i];
            m.have = self.bag.as_ref().filter(|_| !self.icons.manual(&m.id))
                .map(|bag| bag.get(&i).copied().unwrap_or_default());
            if let Some(layer) = &mut self.layer_supplies {
                Arc::make_mut(&mut layer.rows)[i].have = m.have;
            }
        }
    }

    pub fn load_preferences(&mut self, host: &dyn ClientHost) {
        self.mat_layer = true;
        let Ok(path) = ConfigPath::new("materials-v1.json") else { return };
        let fs = host.data_files();
        if !matches!(fs.stat(&path), Ok(Some(stat)) if stat.len<=2048) { return; }
        let Ok(data) = fs.read(&path) else { return };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(&data) else { return };
        self.mat_layer = v["layer"].as_bool().unwrap_or(true);
        self.mat_stacks = v["stacks"].as_bool().unwrap_or(false);
        self.mat_filter = match v["filter"].as_str() {
            Some("enough")=>Filter::Enough, Some("complete")=>Filter::Complete, Some("pending") => Filter::Pending, Some("missing") => Filter::Missing, _ => Filter::All,
        };
        self.mat_sort = match v["order"].as_str() {
            Some("reverse")=>Order::Reverse, Some("pending")=>Order::Pending, Some("missing") => Order::Missing, Some("total") => Order::Total, _ => Order::Name,
        };
        self.mat_query = v["query"].as_str().unwrap_or_default().chars()
            .filter(|&c| !c.is_control() && c!='§').take(48).collect();
    }

    pub fn save_preferences(&mut self, host: &dyn ClientHost) {
        self.mat_save = 0;
        let Ok(path) = ConfigPath::new("materials-v1.json") else { return };
        let filter = match self.mat_filter { Filter::Enough=>"enough", Filter::Complete=>"complete", Filter::All=>"all", Filter::Pending=>"pending", Filter::Missing=>"missing" };
        let order = match self.mat_sort { Order::Reverse=>"reverse", Order::Pending=>"pending", Order::Name=>"name", Order::Total=>"total", Order::Missing=>"missing" };
        let data = serde_json::json!({"layer":self.mat_layer, "stacks":self.mat_stacks,
            "filter":filter, "order":order, "query":self.mat_query});
        if host.data_files().write(&path, data.to_string().as_bytes()).is_err() {
            self.notice = Some((self.lang.text("No se guardaron los filtros.", "Could not save filters.").into(), true));
        }
    }

    pub fn export_materials(&mut self, host: &dyn ClientHost) -> Result<(), String> {
        let path = ConfigPath::new("FinterLab-materials.tsv").map_err(|e|e.to_string())?;
        let mut text = String::from(self.lang.text(
            "Material\tID\tTotal\tColocado\tPendiente\tInventario\tFalta\tPila\n",
            "Material\tID\tTotal\tPlaced\tPending\tInventory\tMissing\tStack\n"));
        let rows = self.material_rows().0;
        let error = self.lang.text("No se pudo exportar la lista.", "Could not export the list.");
        for &i in self.mat_indices.as_deref().ok_or(error)? {
            let m = &rows[i];
            // Resource pack names are untrusted spreadsheet cells.
            let mut name = self.icons.name(&m.id).replace(['\t','\r','\n'], " ");
            if name.trim_start().starts_with(['=', '+', '-', '@']) { name.insert(0, '\''); }
            let num = |n: Option<usize>| n.map(|v| v.to_string()).unwrap_or_default();
            writeln!(text, "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", m.id, m.total, m.placed,
                m.pending(), num(m.have), num(m.missing()), num(self.icons.limit(&m.id))).map_err(|_|error)?;
            if text.len() as u64 > mod_api::DATA_FILE_MAX { return Err(error.into()); }
        }
        host.data_files().write(&path, text.as_bytes()).map_err(|_|error)?;
        self.notice = Some((format!("{}{}", crate::shelf::ROOT, path.as_str()), false));
        Ok(())
    }
}

impl FinterLab {
    pub fn refresh_materials(&self, host: &dyn ClientHost, ui: &mut Panel) {
        let mut reset = !ui.icons.ready;
        let (mut changed, exchanging, uncertain) = {
            let mut st = self.state();
            let exchanging = st.smart.exchanging();
            let uncertain = st.smart.inventory_uncertain();
            let Some(g) = st.guide.as_mut() else { ui.progress = None; return };
            if ui.current.as_ref().is_some_and(|s| !Arc::ptr_eq(&s.clip, &g.view.clip)) {
                ui.progress = None;
                ui.notice = Some((ui.lang.text("La guía cambió. Vuelve a abrir F8.", "Guide changed. Reopen F8.").into(), true));
                return;
            }
            let y = g.view.layer.map(|y| g.min[1]+y);
            reset |= y != ui.layer_supplies.as_ref().map(|l| l.y);
            let dirty = std::mem::take(&mut g.stock.dirty);
            ui.unverified = g.total.unknown;
            let p = g.current();
            if reset {
                g.stock.select_layer(&g.view);
                ui.supplies = Arc::new(g.stock.all.clone());
                ui.layer_supplies = g.stock.layer.as_ref().map(|(y, rows)| LayerSupplies {
                    y: g.min[1]+y, rows: Arc::new(rows.clone()), unverified: p.unknown,
                });
            } else {
                for &i in &dirty {
                    let patch = |m: &mut Material, src: &Material| { m.placed=src.placed; m.need=src.need; };
                    patch(&mut Arc::make_mut(&mut ui.supplies)[i], &g.stock.all[i]);
                    if let (Some(layer), Some((_, rows))) = (&mut ui.layer_supplies, &g.stock.layer) {
                        patch(&mut Arc::make_mut(&mut layer.rows)[i], &rows[i]);
                    }
                }
                if let Some(layer) = &mut ui.layer_supplies { layer.unverified = p.unknown; }
            }
            // A secondary half can change cell progress without changing
            // the ingredient attributed to the foot or lower half.
            if reset || ui.mat_done != p.done {
                ui.progress = Some(format!("{} · {}/{}", g.layer_name(ui.lang), p.done, p.total));
                ui.mat_done = p.done;
            }
            (dirty, exchanging, uncertain)
        };
        if !ui.icons.ready {
            ui.icons = Arc::new(Catalog::read(host, &ui.supplies));
            ui.bag = None;
        }
        if reset { changed.extend(ui.icons.by_key.values().copied()); }
        if uncertain {
            ui.update_bag(None, &mut changed);
            ui.mat_tick = 0;
        } else if exchanging {
            ui.mat_tick = 0;
        } else if reset || ui.mat_tick==0 || ui.pending==Some(Click::MatExport) {
            let bag = host.local_inventory().and_then(|v| count_slots(v.iter().map(|slot| {
                let stack = slot.as_ref()?;
                Some((*ui.icons.by_key.get(&stack.item())?, stack.count() as usize))
            })));
            ui.update_bag(bag, &mut changed);
            ui.mat_tick = 3;
        } else { ui.mat_tick -= 1; }
        if !changed.is_empty() { ui.apply_counts(&changed); }
        if reset { ui.filter_materials(); }
        else if !changed.is_empty() && (ui.mat_filter!=Filter::All || matches!(ui.mat_sort,Order::Missing|Order::Pending)) {
            ui.index_materials(Some(&changed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stability_material_progress_refreshes_even_with_unchanged_rows() {
        struct Client;
        impl mod_api::Host for Client {}
        mod_api::impl_host_areas!(Client);
        impl mod_api::ClientHost for Client {}
        mod_api::impl_client_host_areas!(Client);
        let clip = crate::format::decode(include_bytes!("../../ci/plan/FinterLab-Test.schem"),false).unwrap();
        let mut g = crate::survival::Guide::new(clip.into(),[0;3],(-64,384)).unwrap();
        g.scan(|_,_| crate::survival::Mark::Done);
        let mut ui = Panel::default();
        ui.supplies = Arc::new(g.stock.all.clone());
        ui.bag = Some(Arc::new(Bag::new()));
        ui.mat_tick = 2;
        ui.icons = Arc::new(Catalog{ready:true,..Default::default()});
        g.stock.dirty.clear();
        let app = FinterLab::default();
        app.state().guide = Some(g);
        app.refresh_materials(&Client, &mut ui);
        assert!(ui.progress.as_deref().unwrap().ends_with("16/16"));
        assert!(ui.bag.is_some());
    }

    #[test]
    fn classic_filters_and_sort_use_verified_pending_and_inventory_deficit(){
        let mut ui=Panel::default();
        ui.supplies=Arc::new(vec![
            Material{id:"glass".into(),total:70,placed:30,need:40,have:Some(1)},
            Material{id:"brick".into(),total:64,placed:0,need:64,have:Some(64)},
            Material{id:"stone".into(),total:100,placed:100,need:0,have:None},
        ]);
        for (filter,ids) in [(Filter::Enough,vec![1]),(Filter::Pending,vec![1,0]),(Filter::Complete,vec![2]),(Filter::Missing,vec![0])] {
            ui.mat_filter=filter;ui.filter_materials();
            assert_eq!(**ui.mat_indices.as_ref().unwrap(),ids);
        }
        ui.mat_filter=Filter::All;
        for (order,ids) in [(Order::Reverse,[2,0,1]),(Order::Name,[1,0,2]),(Order::Total,[2,0,1]),(Order::Pending,[1,0,2]),(Order::Missing,[0,1,2])] {
            ui.mat_sort=order;ui.filter_materials();
            assert_eq!(**ui.mat_indices.as_ref().unwrap(),ids);
        }
    }

    #[test]
    fn smart_materials_stack_limits() {
        assert_eq!([64,74,587].map(|n|quantity(n,Some(64))),["1 + 0","1 + 10","9 + 11"]);
        assert_eq!([74,150,320,32].map(|n| quantity(n,Some(64))), ["1 + 10","2 + 22","5 + 0","0 + 32"]);
        assert_eq!(quantity(33,Some(16)), "2 + 1");
        assert_eq!(quantity(64,Some(1)),"64 + 0");
        for limit in [None,Some(0)] { assert_eq!(quantity(64,limit),"–"); }
    }

    #[test]
    fn smart_materials_inventory_and_filtered_order() {
        let mut ui = Panel::default();
        assert_eq!(ui.mat_sort,Order::Name);
        ui.mat_sort=Order::Missing;
        ui.supplies = Arc::new(vec![
            Material { id:"minecraft:oak_log".into(), total:3, placed:0, need:3, have:None },
            Material { id:"minecraft:glass".into(), total:1, placed:0, need:1, have:None },
        ]);
        let mut slots = [None;36];
        assert!(count_slots(slots[..35].iter().copied()).is_none());
        slots[0]=Some((0,1));
        slots[35]=Some((0,2));
        let mut dirty=BTreeSet::from([0,1]);
        ui.update_bag(count_slots(slots.into_iter()), &mut dirty);
        ui.apply_counts(&dirty);
        ui.filter_materials();
        assert_eq!(ui.supplies[0].have,Some(3));
        assert_eq!(ui.supplies[0].placed,0);
        assert_eq!(ui.mat_indices.as_deref().unwrap(), &[1,0]);
        ui.queue(Click::MatFilter);
        assert_eq!(ui.mat_indices.as_deref().unwrap(), &[1]);
        dirty.clear();
        slots.swap(35,8);
        ui.update_bag(count_slots(slots.into_iter()), &mut dirty);
        assert!(dirty.is_empty());
        slots[8]=None;
        ui.update_bag(count_slots(slots.into_iter()), &mut dirty);
        assert_eq!(dirty,BTreeSet::from([0]));
        ui.apply_counts(&dirty);
        ui.index_materials(Some(&dirty));
        assert_eq!(ui.supplies[0].missing(),Some(2));
        assert_eq!(ui.mat_indices.as_deref().unwrap(), &[0,1]);
        slots[27]=Some((0,4));
        ui.update_bag(count_slots(slots.into_iter()), &mut dirty);
        ui.apply_counts(&dirty);
        ui.index_materials(Some(&dirty));
        assert_eq!(ui.supplies[0].missing(),Some(0));
        assert_eq!(ui.mat_indices.as_deref().unwrap(), &[1]);
        dirty.clear();
        ui.update_bag(None, &mut dirty);
        assert!(ui.bag.is_none());
    }
}
