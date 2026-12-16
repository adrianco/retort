//! Hashed timing wheel over series indices (ADR 7: bounded, O(1) insert and remove).
//!
//! Time is divided into slots of [`GRANULARITY_NS`]. An entry sits in the slot
//! of its due time (clamped to the cursor, so an entry that is already due is
//! fired at the next advance). [`Wheel::advance`] visits every slot from the
//! cursor to the current time, inclusive, and fires entries with `due <= now`.
//! Each entry stores its exact due time, so slot wrap-around (deadlines beyond
//! the wheel horizon) only costs extra visits, never an early or late fire.
//! Output is deterministic: slots are visited in time order and each slot's
//! list is walked from its head (most recent insertion first).

pub const GRANULARITY_NS: i64 = 1_000_000;
pub const SLOTS: usize = 4096;
const NIL: u32 = u32::MAX;

pub struct Wheel {
    head: Vec<u32>,
    next: Vec<u32>,
    prev: Vec<u32>,
    slot: Vec<u32>,
    due: Vec<i64>,
    cursor: Option<i64>,
    len: usize,
}

impl Wheel {
    /// Create a wheel for entries `0..capacity`. All storage is allocated here.
    pub fn new(capacity: usize) -> Self {
        Wheel {
            head: vec![NIL; SLOTS],
            next: vec![NIL; capacity],
            prev: vec![NIL; capacity],
            slot: vec![NIL; capacity],
            due: vec![0; capacity],
            cursor: None,
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn contains(&self, id: u32) -> bool {
        self.slot[id as usize] != NIL
    }

    /// Due time of a scheduled entry.
    pub fn due_of(&self, id: u32) -> Option<i64> {
        if self.contains(id) {
            Some(self.due[id as usize])
        } else {
            None
        }
    }

    pub fn insert(&mut self, id: u32, due_ns: i64) {
        self.remove(id);
        let mut s = due_ns.div_euclid(GRANULARITY_NS);
        if let Some(c) = self.cursor {
            if s < c {
                s = c;
            }
        }
        let idx = s.rem_euclid(SLOTS as i64) as usize;
        let i = id as usize;
        let h = self.head[idx];
        self.next[i] = h;
        self.prev[i] = NIL;
        if h != NIL {
            self.prev[h as usize] = id;
        }
        self.head[idx] = id;
        self.slot[i] = idx as u32;
        self.due[i] = due_ns;
        self.len += 1;
    }

    pub fn remove(&mut self, id: u32) {
        if !self.contains(id) {
            return;
        }
        self.unlink(id);
    }

    fn unlink(&mut self, id: u32) {
        let i = id as usize;
        let idx = self.slot[i] as usize;
        let (p, n) = (self.prev[i], self.next[i]);
        if p == NIL {
            self.head[idx] = n;
        } else {
            self.next[p as usize] = n;
        }
        if n != NIL {
            self.prev[n as usize] = p;
        }
        self.next[i] = NIL;
        self.prev[i] = NIL;
        self.slot[i] = NIL;
        self.len -= 1;
    }

    /// Advance the wheel to `now_ns`, calling `fire(id, due_ns)` for each due entry.
    /// Calls with a `now_ns` earlier than the cursor are ignored.
    pub fn advance<F: FnMut(u32, i64)>(&mut self, now_ns: i64, mut fire: F) {
        let now_slot = now_ns.div_euclid(GRANULARITY_NS);
        let from = match self.cursor {
            // first advance: entries may predate it, so scan one full revolution
            None => now_slot.saturating_sub(SLOTS as i64 - 1),
            Some(c) if now_slot < c => return,
            Some(c) => c,
        };
        let start = from.max(now_slot.saturating_sub(SLOTS as i64 - 1));
        let mut a = start;
        while a <= now_slot {
            let idx = a.rem_euclid(SLOTS as i64) as usize;
            let mut cur = self.head[idx];
            while cur != NIL {
                let nxt = self.next[cur as usize];
                if self.due[cur as usize] <= now_ns {
                    let due = self.due[cur as usize];
                    self.unlink(cur);
                    fire(cur, due);
                }
                cur = nxt;
            }
            a += 1;
        }
        self.cursor = Some(now_slot);
    }
}
