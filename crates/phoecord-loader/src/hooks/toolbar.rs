//! Win64 Phoenix action rows are reference-counted nodes, not GPUI Divs.
//! Give the row an empty, named node. Only once GPUI starts layout of that
//! slot do we build an actual GPUI child, with the regular row click route.
use super::{
    ProcessMemory,
    abi::Memory,
    element::{self, Builders, ChildrenLayout},
    kit_draw::KitDraw,
};
use crate::{
    log::Logger,
    ui::{
        kit::{Press, Tone},
        row_ui::{RowAction, quick_button},
    },
};
use phoecord_plugins::translate::{MessageTranslation, shared_translations};
use std::{
    cell::Cell,
    collections::HashMap,
    sync::{
        LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

pub(super) const KEY_BASE: usize = 1 << 16;
const LIMIT: usize = super::click::CALLBACKS / 2;

pub(super) fn toolbar_key(key: usize) -> bool {
    let base = super::row_ui::ROW_KEYS + KEY_BASE;
    (base..base + 2 * LIMIT).contains(&key)
}

pub(super) fn listener(built: &element::Built) {
    if built.clickable {
        event(18, "listener attached");
    } else {
        event(19, "listener missing");
    }
    if !built.hovers {
        event(20, "hover missing");
    }
    if !built.styled {
        event(21, "style missing");
    }
}
const PREFIX: &str = "pct5-";
static WANTED: AtomicBool = AtomicBool::new(false);
static BUILDERS: OnceLock<Builders> = OnceLock::new();
static CLIENT: OnceLock<Client> = OnceLock::new();
static EVENTS: AtomicU32 = AtomicU32::new(0);

fn event(bit: u32, msg: &str) {
    if EVENTS.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        Logger::from_env().log(&format!("translate: toolbar {msg}"));
    }
}

pub fn activate() {
    crate::ui::row_ui::set_native_translate(true);
    WANTED.store(true, Ordering::Release);
    event(15, "hooks installed");
}
pub(super) fn wanted() -> bool {
    WANTED.load(Ordering::Acquire)
}
pub(super) fn layout_failed() {
    WANTED.store(false, Ordering::Release);
    event(0, "layout disabled");
}
pub(super) fn provide(builders: Builders) {
    let _ = BUILDERS.set(builders);
}

// Slots are never rebound. A retained listener must not act on a different
// message even if GPUI keeps it after a row has been recycled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    message: u64,
    channel: u64,
}
#[derive(Default)]
struct Slots {
    by_message: HashMap<u64, usize>,
    by_ptr: HashMap<usize, &'static str>,
    items: Vec<(Binding, &'static str)>,
}
static SLOTS: LazyLock<Mutex<Slots>> = LazyLock::new(Default::default);
fn slots() -> std::sync::MutexGuard<'static, Slots> {
    SLOTS.lock().unwrap_or_else(|e| e.into_inner())
}
impl Slots {
    fn bind(&mut self, b: Binding) -> Option<&'static str> {
        if let Some(&key) = self.by_message.get(&b.message) {
            let (old, name) = self.items[key];
            return (old == b).then_some(name);
        }
        let key = self.items.len();
        if key >= LIMIT {
            return None;
        }
        // Both setters accept a static string. Bound process-lifetime storage
        // separately from the text interner. No message or channel in the id.
        let name: &'static str = Box::leak(format!("{PREFIX}{key:08x}").into_boxed_str());
        self.by_ptr.insert(name.as_ptr() as usize, name);
        self.by_message.insert(b.message, key);
        self.items.push((b, name));
        Some(name)
    }
    fn lookup(&self, name: &[u8]) -> Option<(usize, Binding)> {
        let hex = std::str::from_utf8(name.strip_prefix(PREFIX.as_bytes())?).ok()?;
        let key = usize::from_str_radix(hex, 16).ok()?;
        let (b, label) = *self.items.get(key)?;
        (name == label.as_bytes()).then_some((key, b))
    }
}
pub(super) fn known_static(ptr: usize, len: usize) -> Option<&'static [u8]> {
    if !wanted() || len != PREFIX.len() + 8 {
        return None;
    }
    slots().by_ptr.get(&ptr).map(|name| name.as_bytes())
}

impl Binding {
    fn translated(self) -> Option<bool> {
        let model = shared_translations();
        if model.channel_of(self.message) != Some(self.channel) {
            return None;
        }
        match model.get(self.message) {
            None => Some(false),
            Some(MessageTranslation::Translated { .. }) => Some(true),
            _ => None,
        }
    }
}

pub(super) fn action(key: usize) -> Option<RowAction> {
    let index = key.checked_sub(KEY_BASE)?;
    let b = slots().items.get(index / 2)?.0;
    let restore = index % 2 == 1;
    if b.translated() != Some(restore) {
        event(1, "stale click");
        return None;
    }
    Some(if restore {
        RowAction::Dismiss(b.message)
    } else {
        RowAction::Translate {
            message: b.message,
            channel: b.channel,
        }
    })
}

/// Called before GPUI visits this Div's children, only on the UI thread.
pub(super) unsafe fn layout(div: usize, name: &[u8]) {
    if name == b"hover-bar" {
        event(2, "container laid out");
    }
    if !name.starts_with(PREFIX.as_bytes()) {
        return;
    }
    let Some((key, b)) = slots().lookup(name) else {
        return;
    };
    event(3, "slot laid out");
    let (Some(client), Some(builders), Some(restore)) =
        (CLIENT.get(), BUILDERS.get(), b.translated())
    else {
        return;
    };
    static LAYOUT: OnceLock<Option<ChildrenLayout>> = OnceLock::new();
    // SAFETY: the live GPUI builders on their UI thread.
    let layout = LAYOUT.get_or_init(|| unsafe { builders.probe_children(&ProcessMemory) }.ok());
    let Some(layout) = layout else {
        event(4, "children unknown");
        return;
    };
    if !element::empty_slot(&ProcessMemory, div, layout) {
        event(5, "slot occupied");
        return;
    }
    let press = Press {
        id: format!("pc-quick-{key}"),
        key: KEY_BASE + 2 * key + usize::from(restore),
    };
    let tone = if restore { Tone::Success } else { Tone::Accent };
    let button = quick_button(
        press,
        client.labels[usize::from(restore)].clone(),
        tone,
        restore,
    );
    let kit = KitDraw {
        builders,
        key_base: super::row_ui::ROW_KEYS,
    };
    // SAFETY: the slot belongs to this layout. A fresh child moves in exactly once.
    let ok = unsafe {
        kit.draw(&button)
            .is_some_and(|child| builders.push_into(div, child).is_ok())
    };
    if ok {
        event(6, "action inserted");
        if restore {
            event(7, "restore inserted");
        }
    } else {
        event(8, "insertion refused");
    }
}

type Build = unsafe extern "C-unwind" fn(usize, usize, u8) -> usize;
type Wrap = unsafe extern "C-unwind" fn(usize, f32) -> usize;
type Name = unsafe extern "C-unwind" fn(usize, *const u8, usize) -> usize;
struct Client {
    build: Build,
    wrap: Wrap,
    new: unsafe extern "C-unwind" fn() -> usize,
    name: Name,
    test: Name,
    append: unsafe extern "C-unwind" fn(usize, usize) -> usize,
    labels: [String; 2],
}

thread_local! {static ACTIVE:Cell<Option<Binding>>=const{Cell::new(None)};}
struct Scope(Option<Binding>);
impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
    }
}

fn binding(state: usize) -> Option<Binding> {
    // Both verified builders copy this field into the native button context.
    let message = ProcessMemory.word(state.checked_add(0x58)?)? as u64;
    let channel = shared_translations().channel_of(message)?;
    Some(Binding { message, channel })
}
unsafe extern "C-unwind" fn build(state: usize, row: usize, animate: u8) -> usize {
    let client = CLIENT.get().expect("prepared");
    let current = std::panic::catch_unwind(|| {
        event(9, "builder entered");
        let value = binding(state);
        if value.is_none() {
            event(10, "message unknown");
        }
        value
    })
    .ok()
    .flatten();
    let _scope = Scope(ACTIVE.replace(current));
    // SAFETY: unmodified Win64 call; also covers the compact tail-call branch.
    unsafe { (client.build)(state, row, animate) }
}

// A Phoenix node has two reference counts followed by its payload. The
// verified append implementation uses SmallVec<[Node;1]> at payload+0xb0.
fn children(mem: &dyn Memory, owner: usize) -> Option<(usize, usize)> {
    if owner < 65536
        || !owner.is_multiple_of(8)
        || owner.checked_add(0xe8).is_none()
        || mem.word(owner)? != 1
        || mem.word(owner + 8)? != 1
    {
        return None;
    }
    let area = owner + 0xc0;
    let cap = mem.word(area + 32)?;
    if cap <= 1 {
        return Some((area, cap));
    }
    let ptr = mem.word(area)?;
    let len = mem.word(area + 8)?;
    (ptr >= 65536
        && ptr.is_multiple_of(8)
        && cap <= 4096
        && len <= cap
        && len <= 64
        && ptr.checked_add(len * 32).is_some())
    .then_some((ptr, len))
}

/// Only rotate the just-grown unique list when its last entry is precisely
/// the node that was transferred. Otherwise leave the appended child last.
unsafe fn first(owner: usize, slot: usize, before: usize) -> bool {
    let Some((ptr, len)) = children(&ProcessMemory, owner) else {
        return false;
    };
    if len != before + 1 || len < 2 {
        return false;
    }
    let last = ptr + before * 32;
    if ProcessMemory.word(last).map(|w| w as u32) != Some(0)
        || ProcessMemory.word(last + 8) != Some(slot)
    {
        return false;
    }
    // SAFETY: the native append just initialized these 32-byte slots on a
    // unique node. Move opaque bytes, including potentially uninitialized padding.
    unsafe {
        std::slice::from_raw_parts_mut(ptr as *mut std::mem::MaybeUninit<[u64; 4]>, len)
            .rotate_right(1)
    };
    true
}

unsafe extern "C-unwind" fn wrap(content: usize, opacity: f32) -> usize {
    let client = CLIENT.get().expect("prepared");
    let owner = Cell::new(content);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        event(11, "wrap entered");
        let Some(b) = ACTIVE.take() else { return };
        if !wanted() || !super::element_ids::hooked() {
            event(17, "layout pending");
            return;
        }
        if b.translated().is_none() {
            return;
        }
        event(16, "message bound");
        let Some(name) = slots().bind(b) else {
            event(12, "binding refused");
            return;
        };
        let count = children(&ProcessMemory, content).map(|(_, n)| n);
        // SAFETY: the three functions and ownership transfer are the exact
        // sequence used by wrap. No native action, icon or callback is forged.
        unsafe {
            let slot = (client.new)();
            if slot == 0 {
                return;
            }
            let slot = (client.name)(slot, name.as_ptr(), name.len());
            if slot == 0 {
                return;
            }
            let slot = (client.test)(slot, name.as_ptr(), name.len());
            if slot == 0 {
                return;
            }
            owner.set((client.append)(content, slot));
            if count.is_some_and(|n| first(owner.get(), slot, n)) {
                event(13, "slot first");
            } else {
                event(14, "slot appended");
            }
        }
    }));
    // SAFETY: always forward the current owner, including after copy-on-write.
    unsafe { (client.wrap)(owner.get(), opacity) }
}

/// # Safety
/// scan and base must describe the unpatched running Phoenix image.
pub unsafe fn prepare(
    log: &Logger,
    set: &mut crate::hook::HookSet,
    scan: &crate::found::Scan<'_>,
    base: usize,
) -> bool {
    if !cfg!(windows) || super::skip::skipped("hover_bar") || super::skip::skipped("element_ids") {
        return false;
    }
    let Some(builders) = BUILDERS.get() else {
        log.log("translate: toolbar disabled or row controls unavailable");
        return false;
    };
    let Some(h) = scan
        .structural
        .and_then(|s| s.targets.hover_bar.as_ref().ok())
        .filter(|h| h.mount.is_some())
    else {
        log.log("translate: toolbar unsupported node ABI");
        return false;
    };
    let [new, name, test] = h.mount.unwrap();
    let config = phoecord_transport::config::Config::load(
        &phoecord_transport::config::Paths::resolve().config,
    )
    .unwrap_or_default();
    if !crate::worker::row_settings(&config).translate_button {
        return false;
    }
    let tr = phoecord_i18n::Localizer::new(&crate::ui::settings::language(&config));
    let before = set.len();
    let mut add = || -> Result<(), String> {
        // SAFETY: the locator checks both Win64 branches and the node ABI.
        unsafe {
            let original = set
                .add((base + h.build) as *const (), build as Build as *const ())
                .map_err(|e| e.to_string())?
                .original() as usize;
            let wrapper = set
                .add((base + h.wrap) as *const (), wrap as Wrap as *const ())
                .map_err(|e| e.to_string())?
                .original() as usize;
            CLIENT
                .set(Client {
                    build: std::mem::transmute::<usize, Build>(original),
                    wrap: std::mem::transmute::<usize, Wrap>(wrapper),
                    new: std::mem::transmute::<usize, unsafe extern "C-unwind" fn() -> usize>(
                        base + new,
                    ),
                    name: std::mem::transmute::<usize, Name>(base + name),
                    test: std::mem::transmute::<usize, Name>(base + test),
                    append: std::mem::transmute::<
                        usize,
                        unsafe extern "C-unwind" fn(usize, usize) -> usize,
                    >(base + h.append),
                    labels: [
                        tr.t("phoenix-translate-button"),
                        tr.t("phoenix-translate-original"),
                    ],
                })
                .map_err(|_| "already prepared".to_owned())?;
        }
        Ok(())
    };
    if let Err(e) = add() {
        let _ = set.roll_back(before);
        log.log(&format!("translate: toolbar setup refused ({e})"));
        return false;
    }

    if builders.icons.is_none() {
        log.log("translate: toolbar svg unavailable");
    }
    log.log("translate: toolbar node bridge ready");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_slot_never_retargets_or_exposes_ids() {
        let mut map = Slots::default();
        let a = Binding {
            message: 123456789,
            channel: 234567891,
        };
        let b = Binding {
            message: a.message + 1,
            ..a
        };
        let first = map.bind(a).unwrap();
        let second = map.bind(b).unwrap();
        assert_ne!(first, second);
        assert!(!first.contains("123456789"));
        assert_eq!(map.bind(a), Some(first));
        assert_eq!(map.bind(Binding { channel: 0, ..a }), None);
        assert_eq!(map.lookup(first.as_bytes()), Some((0, a)));
        assert_eq!(map.lookup(second.as_bytes()), Some((1, b)));
        assert_eq!(map.lookup(b"pct5-1"), None);
        assert_eq!(map.lookup(b"hover-bar-more"), None);
    }

    #[test]
    fn current_action_matches_the_proxy_snapshot() {
        let model = shared_translations();
        let b = Binding {
            message: 987654321045670001,
            channel: 987654321045670002,
        };
        model.put_channel(b.message, b.channel);
        let id = slots().bind(b).unwrap();
        let key = KEY_BASE + 2 * slots().lookup(id.as_bytes()).unwrap().0;
        assert_eq!(
            action(key),
            Some(RowAction::Translate {
                message: b.message,
                channel: b.channel
            })
        );
        model.put(b.message, MessageTranslation::Translating);
        assert_eq!(action(key), None);
        for native in [true, false] {
            model.put(
                b.message,
                MessageTranslation::Translated {
                    native,
                    text: String::new(),
                    source_language: String::new(),
                },
            );
            assert_eq!(action(key), None);
            assert_eq!(action(key + 1), Some(RowAction::Dismiss(b.message)));
        }
        model.dismiss(b.message);
        assert_eq!(action(key + 1), None);
        model.put_channel(b.message, b.channel + 1);
        assert_eq!(action(key), None);
    }

    #[test]
    fn native_smallvec_reorders_only_a_verified_new_child() {
        for n in [1, 3, 7, 17, 31] {
            let mut list: Vec<[usize; 4]> = (0..=n).map(|i| [0, 65536 + i * 8, i, 0]).collect();
            let slot = list[n][1];
            let old = list.clone();
            let mut owner = [0usize; 32];
            owner[0] = 1;
            owner[1] = 1;
            owner[24] = list.as_mut_ptr() as usize;
            owner[25] = list.len();
            owner[28] = list.capacity();
            let ptr = owner.as_ptr() as usize;
            // SAFETY: synthetic owner and its initialized heap storage are live.
            unsafe {
                assert!(!first(ptr, slot + 8, n));
                assert!(!first(ptr, slot, n + 1));
                owner[0] = 2;
                std::hint::black_box(&owner);
                assert!(!first(ptr, slot, n));
                assert_eq!(list, old);
                owner[0] = 1;
                std::hint::black_box(&owner);
                assert!(first(ptr, slot, n));
            }
            assert_eq!(list[0], old[n]);
            assert_eq!(&list[1..], &old[..n]);
        }
    }

    #[test]
    fn nested_and_consumed_contexts_are_restored() {
        let a = Binding {
            message: 1,
            channel: 2,
        };
        let b = Binding {
            message: 3,
            channel: 4,
        };
        let _outer = Scope(ACTIVE.replace(Some(a)));
        {
            let _nested = Scope(ACTIVE.replace(Some(b)));
            assert_eq!(ACTIVE.take(), Some(b));
            assert_eq!(ACTIVE.take(), None);
        }
        assert_eq!(ACTIVE.take(), Some(a));
    }
}
