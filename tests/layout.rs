// A stand-alone two-column layout experiment. No public keys or user callbacks.
#[derive(Default)]
struct Chunk {
    x: Vec<i32>,
    velocity: Vec<i32>,
    slots: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Location {
    chunk: u32,
    row: u32,
}

struct Slot(u32);

#[derive(Default)]
struct Storage<const WIDTH: usize> {
    chunks: Vec<Chunk>,
    locations: Vec<Option<Location>>,
    free: Vec<u32>,
}

impl<const WIDTH: usize> Storage<WIDTH> {
    fn push(&mut self, x: i32, v: i32) -> Slot {
        assert!(WIDTH > 0);
        let added = self.chunks.last().is_none_or(|c| c.x.len() == WIDTH);
        let index = if added {
            self.chunks.len()
        } else {
            self.chunks.len() - 1
        };
        let row = if added { 0 } else { self.chunks[index].x.len() };
        let pos = Location {
            chunk: u32::try_from(index).expect("chunk limit"),
            row: u32::try_from(row).expect("row limit"),
        };
        let slot = self.free.pop().unwrap_or_else(|| {
            let id = u32::try_from(self.locations.len()).expect("slot limit");
            self.locations.push(None);
            id
        });
        if added {
            self.chunks.push(Chunk::default());
        }
        let c = &mut self.chunks[index];
        c.x.push(x);
        c.velocity.push(v);
        c.slots.push(slot);
        self.locations[slot as usize] = Some(pos);
        Slot(slot)
    }

    fn get(&self, id: &Slot) -> (i32, i32) {
        let p = self.locations[id.0 as usize].unwrap();
        let c = &self.chunks[p.chunk as usize];
        (c.x[p.row as usize], c.velocity[p.row as usize])
    }

    fn remove(&mut self, id: Slot) -> (i32, i32) {
        let original = self.get(&id);
        let p = self.locations[id.0 as usize].take().unwrap();
        let last = self.chunks.last_mut().unwrap();
        let x = last.x.pop().unwrap();
        let v = last.velocity.pop().unwrap();
        let moved = last.slots.pop().unwrap();
        if last.x.is_empty() {
            self.chunks.pop();
        }
        if moved != id.0 {
            let dest = &mut self.chunks[p.chunk as usize];
            let row = p.row as usize;
            dest.x[row] = x;
            dest.velocity[row] = v;
            dest.slots[row] = moved;
            self.locations[moved as usize] = Some(p);
        }
        self.free.push(id.0);
        original
    }
}

#[test]
fn an_empty_last_chunk_can_fill_a_hole_in_the_first() {
    let mut t = Storage::<2>::default();
    let a = t.push(1, 101);
    let b = t.push(2, 102);
    let c = t.push(3, 103);
    assert_eq!(t.remove(a), (1, 101));
    assert_eq!(t.chunks.len(), 1);
    assert_eq!(t.get(&c), (3, 103));
    let d = t.push(4, 104);
    assert_eq!(t.get(&b), (2, 102));
    assert_eq!(t.remove(c), (3, 103));
    assert_eq!(t.remove(b), (2, 102));
    assert_eq!(t.remove(d), (4, 104));
    assert!(t.chunks.is_empty());
}

fn replay<const WIDTH: usize>() {
    let mut store = Storage::<WIDTH>::default();
    let mut live = Vec::new();
    for i in 0..2048 {
        live.push((store.push(i, -i), i));
        if i % 3 != 0 {
            let (slot, value) = live.remove((i as usize * 19) % live.len());
            assert_eq!(store.remove(slot), (value, -value));
        }
        if i % 31 == 0 {
            for (slot, value) in &live {
                assert_eq!(store.get(slot), (*value, -*value));
            }
        }
    }
    for (slot, value) in live {
        assert_eq!(store.remove(slot), (value, -value));
    }
    assert!(store.chunks.is_empty());
}

#[test]
fn the_same_operations_work_at_multiple_widths() {
    replay::<1>();
    replay::<3>();
    replay::<64>();
    replay::<4096>();
}

#[cfg(target_pointer_width = "64")]
#[test]
fn a_number_outside_u32_is_rejected_before_truncation() {
    assert!(u32::try_from(u32::MAX as usize + 1).is_err());
}
