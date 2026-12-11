//! The commissions: every puzzle on the bench, with the keeper's reference solution.

use crate::hex::h;
use crate::plan::Op;
use crate::sim::{Feeder, Goal, Instr, Kind, Puzzle, Shape};
use Instr::*;
use Kind::*;

pub const CHAPTERS: [&str; 6] = ["FIRST CUTTINGS", "THE CIDER CONTRACT", "SUN AND FROST", "THE GREYING", "HEARTWOOD", "THE MOTHER TREE"];

fn base(id: &str, title: &str, chapter: usize, blurb: &str, tip: &str, radius: i32, mounts: &[(i32, i32)], reaches: &[u8], tools: &[Instr]) -> Puzzle {
    let mut t = tools.to_vec();
    if !t.contains(&Wait) {
        t.push(Wait);
    }
    Puzzle {
        id: id.into(),
        title: title.into(),
        chapter,
        blurb: blurb.into(),
        tip: tip.into(),
        finale: None,
        radius,
        blocked: vec![],
        sun: vec![],
        frost: vec![],
        mounts: mounts.iter().map(|&(q, r)| h(q, r)).collect(),
        max_arms: mounts.len(),
        reaches: reaches.to_vec(),
        tools: t,
        feeders: vec![],
        goals: vec![],
        preset: vec![],
        sol_arms: vec![],
        solution: vec![],
        ledger: [(1, 2); 3],
    }
}

fn feed(p: &mut Puzzle, shape: Shape, q: i32, r: i32) {
    p.feeders.push(Feeder { shape, at: h(q, r) });
}

fn goal(p: &mut Puzzle, shape: Shape, q: i32, r: i32, count: u32) {
    p.goals.push(Goal { shape, at: h(q, r), count });
}

fn rep(n: usize, ops: &[Op]) -> Vec<Op> {
    (0..n).flat_map(|_| ops.iter().cloned()).collect()
}

fn go(arm: usize, q: i32, r: i32) -> Op {
    Op::Goto(arm, h(q, r))
}
fn grab(a: usize) -> Op {
    Op::Grab(a)
}
fn drop_(a: usize) -> Op {
    Op::Drop(a)
}
fn graft(a: usize) -> Op {
    Op::Graft(a)
}
fn sever(a: usize) -> Op {
    Op::Sever(a)
}
fn twist(a: usize, k: i8) -> Op {
    Op::Twist(a, k)
}
fn wait(n: u32) -> Op {
    Op::Wait(n)
}

const BASIC: [Instr; 4] = [RotL, RotR, Grab, Drop];
const REACH: [Instr; 6] = [RotL, RotR, Grab, Drop, Ext, Ret];

pub fn all() -> Vec<Puzzle> {
    let mut v = vec![
        fetch(), splice(), long_reach(), handoff(),
        pearapple(), crooked_row(), triangle(), clean_cut(),
        first_warmth(), ripening(), two_seasons(), sunroom(),
        the_row(), five_trees(), zigzag(),
        wrapped_heart(), sun_graft(), heart_row(),
        old_wood(), scatter(), mother(), fallow(),
    ];
    for p in &mut v {
        crate::score::seed_ledger(p);
    }
    v
}

pub fn find(id: &str) -> Option<Puzzle> {
    all().into_iter().find(|p| p.id == id)
}

fn fetch() -> Puzzle {
    let mut p = base("fetch", "FETCH AND CARRY", 0, "A neighbour wants two sap cuttings moved from the stock bed to the wax table. Nothing fancy. Take your time.", "Swing the arm to a cutting, GRAB, swing to the wax table, DROP. The program loops until the order is filled.", 2, &[(0, 0)], &[1], &BASIC);
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Sap), 1, 0);
    goal(&mut p, Shape::one(Sap), -1, 1, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, -1, 1), drop_(0)]);
    p
}

fn splice() -> Puzzle {
    let mut p = base("splice", "THE FIRST SPLICE", 0, "One leaf cutting, one sap cutting, bonded edge to edge. The old man's apprentices all begin here.", "GRAFT bonds the cell under the hand to every cell touching it. Place both cuttings side by side, then GRAFT.", 2, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop, Graft]);
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Sap), 1, 0);
    feed(&mut p, Shape::one(Leaf), 0, -1);
    goal(&mut p, Shape::solid(&[(0, 1, Sap), (-1, 1, Leaf)]), 0, 0, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, 0, -1), grab(0), go(0, -1, 1), drop_(0), graft(0)]);
    p
}

fn long_reach() -> Puzzle {
    let mut p = base("reach", "OVER THE HEDGE", 0, "The bark cuttings come in on the far side of the hedge. Three of them, to the other end of the bench.", "EXTEND and RETRACT slide the hand along its arm. A held cutting cannot swing through the hedge: pull it in first.", 3, &[(0, 0)], &[2], &REACH);
    p.blocked = vec![h(0, 2), h(0, -2)];
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::one(Bark), 2, 0);
    goal(&mut p, Shape::one(Bark), -2, 0, 3);
    p.sol_arms = vec![(0, 2)];
    p.solution = rep(3, &[go(0, 2, 0), grab(0), go(0, -2, 0), drop_(0)]);
    p
}

fn handoff() -> Puzzle {
    let mut p = base("handoff", "TWO HANDS", 0, "Roots from the west bed must reach the east bench. No single arm is long enough, and the old man will not pay for one.", "Open the ARMS menu (M) and mount an arm on each side. One drops where the other can pick up.", 3, &[(-2, 0), (2, 0)], &[2], &REACH);
    feed(&mut p, Shape::one(Root), -3, 0);
    goal(&mut p, Shape::one(Root), 3, 0, 3);
    p.sol_arms = vec![(0, 2), (1, 2)];
    p.solution = rep(3, &[go(0, -3, 0), grab(0), go(0, 0, 0), drop_(0), go(1, 0, 0), grab(1), go(1, 3, 0), drop_(1)]);
    p
}

fn pearapple() -> Puzzle {
    let mut p = base("pearapple", "PEARAPPLE", 1, "Brandt and Sons will take every pearapple we can make: a rooted pair with a fruit on the end, in a straight line.", "Grab one cell and its whole bonded stock moves with it. A reach-3 arm can fetch the far fruit.", 3, &[(0, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft]);
    p.preset = vec![(0, 3)];
    feed(&mut p, Shape::line(&[Root, Sap], 0), 1, 0);
    feed(&mut p, Shape::one(Fruit), 3, 0);
    goal(&mut p, Shape::solid(&[(0, 1, Root), (0, 2, Sap), (0, 3, Fruit)]), 0, 0, 2);
    p.sol_arms = vec![(0, 3)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, 3, 0), grab(0), go(0, 0, 3), drop_(0), graft(0)]);
    p
}

fn crooked_row() -> Puzzle {
    let mut p = base("crooked", "A CROOKED ROW", 1, "The cider press takes cuttings in a bent line, three long. Do not ask why.", "TWIST turns the held cutting about the hand without moving the hand. Grab the end, twist, drop.", 3, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop, TwistL, TwistR]);
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::line(&[Root, Bark, Leaf], 0), 1, 0);
    goal(&mut p, Shape::line(&[Root, Bark, Leaf], 2).shifted(1, 0), 0, 0, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), twist(0, 2), drop_(0)]);
    p
}

fn triangle() -> Puzzle {
    let mut p = base("triangle", "THREE IN A BED", 1, "A cluster graft: three cuttings, every one bonded to every other. A single splice will not hold.", "Twist a bonded pair so one end leaves the arm's reach lines, then slot a third cutting against both and GRAFT.", 3, &[(0, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft, TwistL, TwistR]);
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::line(&[Root, Sap], 0), 1, 0);
    feed(&mut p, Shape::one(Leaf), 2, -2);
    goal(&mut p, Shape::solid(&[(1, 0, Root), (1, 1, Sap), (2, 0, Leaf)]), 0, 0, 2);
    p.sol_arms = vec![(0, 2)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), twist(0, 1), drop_(0), go(0, 2, -2), grab(0), go(0, 2, 0), drop_(0), graft(0)]);
    p
}

fn clean_cut() -> Puzzle {
    let mut p = base("cleancut", "A CLEAN CUT", 1, "Brandt wants the fruit and the bark kept apart. Our stock arrives joined, as it always does.", "SEVER cuts every bond on the cell under the hand. Cut first, then carry each piece to its own bed.", 3, &[(0, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Sever]);
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::line(&[Fruit, Bark], 0), 1, 0);
    goal(&mut p, Shape::one(Fruit), -1, 0, 2);
    goal(&mut p, Shape::one(Bark), 0, -2, 2);
    p.sol_arms = vec![(0, 2)];
    p.solution = rep(2, &[go(0, 1, 0), sever(0), grab(0), go(0, -1, 0), drop_(0), go(0, 2, 0), grab(0), go(0, 0, -2), drop_(0)]);
    p
}

fn first_warmth() -> Puzzle {
    let mut p = base("warmth", "FIRST WARMTH", 2, "The agronomist's sunlamp is lit. A sap cutting left under it turns to leaf in a few cycles. Bring leaves.", "A cell on a SUN tile ripens every two cycles: sap, leaf, fruit. Put it down and let the lamp work.", 2, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop]);
    p.sun = vec![h(0, 1)];
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Sap), 1, 0);
    goal(&mut p, Shape::one(Leaf), 0, 1, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, 0, 1), drop_(0), wait(1)]);
    p
}

fn ripening() -> Puzzle {
    let mut p = base("ripening", "LET IT RIPEN", 2, "A fruit on a root, bonded. We grow our own fruit now: sap goes under the lamp, root waits by the bench.", "Sap becomes leaf, then fruit, two cycles each. Graft when it is ripe, or before: the bond will wait for it.", 2, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop, Graft, Wait]);
    p.sun = vec![h(0, -1)];
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Sap), 1, 0);
    feed(&mut p, Shape::one(Root), -1, 0);
    goal(&mut p, Shape::solid(&[(0, -1, Fruit), (-1, 0, Root)]), 0, 0, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, 0, -1), drop_(0), graft(0), wait(4)]);
    p
}

fn two_seasons() -> Puzzle {
    let mut p = base("seasons", "TWO SEASONS", 2, "A sap grown up and a fruit sent back down, grafted together: spring and autumn on one stem. The agronomist has a theory.", "FROST tiles run it backwards: fruit to leaf to sap. Fruit stays fruit on sun, sap stays sap on frost, so the bond can wait for them.", 2, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop, Graft, Wait]);
    p.sun = vec![h(-1, 1)];
    p.frost = vec![h(0, 1)];
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Fruit), 1, 0);
    feed(&mut p, Shape::one(Sap), 0, -1);
    goal(&mut p, Shape::solid(&[(0, 1, Sap), (-1, 1, Fruit)]), 0, 0, 2);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(2, &[go(0, 1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, 0, -1), grab(0), go(0, -1, 1), drop_(0), graft(0), wait(3)]);
    p
}

fn sunroom() -> Puzzle {
    let mut p = base("sunroom", "THE SUNROOM", 2, "Six fruit for the market, as fast as the lamps allow. Two lamps, one arm.", "While one cutting ripens the arm can fetch the next. Count the cycles: the ledger rewards a full row of lamps.", 2, &[(0, 0)], &[1], &[RotL, RotR, Grab, Drop, Wait]);
    p.sun = vec![h(0, 1), h(-1, 1)];
    p.preset = vec![(0, 1)];
    feed(&mut p, Shape::one(Sap), 1, 0);
    goal(&mut p, Shape::one(Fruit), 0, 1, 3);
    goal(&mut p, Shape::one(Fruit), -1, 1, 3);
    p.sol_arms = vec![(0, 1)];
    p.solution = rep(3, &[go(0, 1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, 1, 0), grab(0), go(0, -1, 1), drop_(0), wait(4)]);
    p
}

fn the_row() -> Puzzle {
    let mut p = base("row", "THE ROW", 3, "Three trees in a row, as the old surveys show them. Left hand brings the root, right hand the leaf, and the sap goes in the middle.", "Two arms work at once: the program has a track for each. Both reach the middle hex.", 3, &[(-2, 0), (2, 0)], &[2], &REACH.iter().chain(&[Graft]).copied().collect::<Vec<_>>());
    feed(&mut p, Shape::one(Root), -3, 0);
    feed(&mut p, Shape::one(Sap), 0, -2);
    feed(&mut p, Shape::one(Leaf), 3, 0);
    goal(&mut p, Shape::solid(&[(-1, 0, Root), (0, 0, Sap), (1, 0, Leaf)]), 0, 0, 3);
    p.sol_arms = vec![(0, 2), (1, 2)];
    p.solution = rep(3, &[go(0, -3, 0), grab(0), go(0, -1, 0), drop_(0), go(0, 0, -2), grab(0), go(0, 0, 0), drop_(0), go(1, 3, 0), grab(1), go(1, 1, 0), drop_(1), graft(0)]);
    p
}


fn five_trees() -> Puzzle {
    let mut p = base("five", "FIVE TREES", 3, "The old survey shows five trees in the west row, root to bark. Ask Dessa Thorne why they are all the same tree.", "Two long arms, five cuttings. Grafting at a middle cell bonds both of its neighbours at once.", 4, &[(-3, 0), (3, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft]);
    feed(&mut p, Shape::one(Root), -3, 1);
    feed(&mut p, Shape::one(Sap), -3, -1);
    feed(&mut p, Shape::one(Fruit), 0, -3);
    feed(&mut p, Shape::one(Leaf), 3, 1);
    feed(&mut p, Shape::one(Bark), 3, -1);
    goal(&mut p, Shape::solid(&[(-2, 0, Root), (-1, 0, Sap), (0, 0, Fruit), (1, 0, Leaf), (2, 0, Bark)]), 0, 0, 2);
    p.sol_arms = vec![(0, 3), (1, 3)];
    p.solution = rep(2, &[go(0, -3, 1), grab(0), go(0, -2, 0), drop_(0), go(0, -3, -1), grab(0), go(0, -1, 0), drop_(0), go(0, 0, -3), grab(0), go(0, 0, 0), drop_(0), go(1, 3, 1), grab(1), go(1, 1, 0), drop_(1), go(1, 3, -1), grab(1), go(1, 2, 0), drop_(1), go(0, -1, 0), graft(0), go(1, 1, 0), graft(1)]);
    p
}

fn zigzag() -> Puzzle {
    let mut p = base("zigzag", "THE ZIGZAG", 3, "A graft that bends twice, to hold a crooked wall. Every tree in the valley bends the same way, which is the odd part.", "Twist a bonded pair to turn a corner, then graft the next cutting on where it lands.", 3, &[(0, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft, TwistL, TwistR]);
    p.preset = vec![(0, 3)];
    feed(&mut p, Shape::line(&[Root, Sap], 0), 1, 0);
    feed(&mut p, Shape::one(Fruit), -2, 2);
    feed(&mut p, Shape::one(Leaf), -3, 3);
    let ops = vec![go(0, 1, 0), grab(0), twist(0, 1), drop_(0), go(0, -2, 2), grab(0), go(0, 0, 2), drop_(0), graft(0), go(0, -3, 3), grab(0), go(0, 0, 3), drop_(0), graft(0)];
    p.sol_arms = vec![(0, 3)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(1, 0)), at: h(0, 0), count: 2 });
    p.solution = rep(2, &ops);
    p
}

fn wrapped_heart() -> Puzzle {
    let mut p = base("wrapped", "HEART IN BARK", 4, "Maren's note: the Heart cell cannot be grafted bare. Wrap it in bark on three sides, then bond it all at once.", "The Heart stands where it spawns. Bring bark to three of its sides, then put the hand over the Heart and GRAFT.", 3, &[(0, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft]);
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::one(Heart), 1, 0);
    feed(&mut p, Shape::one(Bark), -1, 0);
    let ops = vec![go(0, -1, 0), grab(0), go(0, 2, 0), drop_(0), go(0, -1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, -1, 0), grab(0), go(0, 1, -1), drop_(0), go(0, 1, 0), graft(0)];
    p.sol_arms = vec![(0, 2)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(1, 0)), at: h(0, 0), count: 2 });
    p.solution = rep(2, &ops);
    p
}

fn sun_graft() -> Puzzle {
    let mut p = base("sungraft", "SUN GRAFT", 4, "The Heart takes fruit, but only fruit it has watched ripen. Grow one beside it, under the lamp.", "Sap on the SUN tile becomes fruit in four cycles. Wrap the Heart while it ripens, and graft when the fruit is ready.", 3, &[(0, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft, Wait]);
    p.sun = vec![h(2, 0)];
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::one(Heart), 1, 0);
    feed(&mut p, Shape::one(Sap), -1, 0);
    feed(&mut p, Shape::one(Bark), -2, 0);
    let ops = vec![go(0, -1, 0), grab(0), go(0, 2, 0), drop_(0), go(0, -2, 0), grab(0), go(0, 0, 1), drop_(0), go(0, -2, 0), grab(0), go(0, 1, -1), drop_(0), wait(1), go(0, 1, 0), graft(0)];
    p.sol_arms = vec![(0, 2)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(1, 0)), at: h(0, 0), count: 2 });
    p.solution = rep(2, &ops);
    p
}

fn heart_row() -> Puzzle {
    let mut p = base("heartrow", "THE HEART ROW", 4, "Bark on one side, a ripened fruit on the other, the Heart between. The row Orrel drew on the back of every letter.", "Both arms can work at once. Start the sap ripening first, then carry the rest.", 3, &[(-2, 0), (2, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft, Wait]);
    p.sun = vec![h(1, 0)];
    feed(&mut p, Shape::one(Bark), -3, 0);
    feed(&mut p, Shape::one(Heart), 0, -2);
    feed(&mut p, Shape::one(Sap), 3, 0);
    let ops = vec![go(1, 3, 0), grab(1), go(1, 1, 0), drop_(1), go(0, -3, 0), grab(0), go(0, -1, 0), drop_(0), go(0, 0, -2), grab(0), go(0, 0, 0), drop_(0), graft(0), wait(2)];
    p.sol_arms = vec![(0, 2), (1, 2)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(0, 0)), at: h(0, 0), count: 3 });
    p.solution = rep(3, &ops);
    p
}

fn old_wood() -> Puzzle {
    let mut p = base("oldwood", "THE OLD WOOD", 5, "The oldest row in the valley, the one the Mother stands in: fruit risen from sap, leaves, the Heart, and a fruit gone back to sap.", "Sun on the left, frost on the right. Plan the long waits so both arms keep working.", 4, &[(-3, 0), (3, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft, Wait]);
    p.sun = vec![h(-2, 0)];
    p.frost = vec![h(2, 0)];
    feed(&mut p, Shape::one(Sap), -3, 1);
    feed(&mut p, Shape::one(Leaf), -3, -1);
    feed(&mut p, Shape::one(Heart), 0, -3);
    feed(&mut p, Shape::one(Leaf), 3, 1);
    feed(&mut p, Shape::one(Fruit), 3, -1);
    let ops = vec![go(0, -3, 1), grab(0), go(0, -2, 0), drop_(0), go(1, 3, -1), grab(1), go(1, 2, 0), drop_(1), go(0, -3, -1), grab(0), go(0, -1, 0), drop_(0), go(0, 0, -3), grab(0), go(0, 0, 0), drop_(0), go(1, 3, 1), grab(1), go(1, 1, 0), drop_(1), go(0, -1, 0), graft(0), go(1, 1, 0), graft(1), wait(2)];
    p.sol_arms = vec![(0, 3), (1, 3)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(0, 0)), at: h(0, 0), count: 2 });
    p.solution = rep(2, &ops);
    p
}

fn scatter() -> Puzzle {
    let mut p = base("scatter", "SCATTER", 5, "No more Heart. Cut every cluster apart and send the cuttings out to the valley, one to a bed, to take root where they like.", "SEVER the middle cell and the chain falls into three. Carry each piece to its own bed.", 3, &[(0, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Sever, Wait]);
    p.finale = Some("scatter".into());
    p.preset = vec![(0, 3)];
    feed(&mut p, Shape::line(&[Fruit, Leaf, Fruit], 0), 1, 0);
    goal(&mut p, Shape::one(Fruit), -1, 0, 3);
    goal(&mut p, Shape::one(Fruit), 0, 3, 3);
    goal(&mut p, Shape::one(Leaf), 0, -2, 3);
    p.sol_arms = vec![(0, 3)];
    p.solution = rep(3, &[go(0, 2, 0), sever(0), go(0, 1, 0), grab(0), go(0, -1, 0), drop_(0), go(0, 3, 0), grab(0), go(0, 0, 3), drop_(0), go(0, 2, 0), grab(0), go(0, 0, -2), drop_(0)]);
    p
}

fn mother() -> Puzzle {
    let mut p = base("mother", "THE NEW MOTHER", 5, "One more Heart graft: bark on three sides, a root on the long side. The Mother will not outlast the winter. This is what comes after her.", "The star from HEART IN BARK, and a root grafted to its far side.", 3, &[(0, 0)], &[3], &[RotL, RotR, Grab, Drop, Ext, Ret, Graft]);
    p.finale = Some("heart".into());
    p.preset = vec![(0, 3)];
    feed(&mut p, Shape::one(Heart), 1, 0);
    feed(&mut p, Shape::one(Bark), -1, 0);
    feed(&mut p, Shape::one(Root), -3, 0);
    let ops = vec![go(0, -1, 0), grab(0), go(0, 2, 0), drop_(0), go(0, -1, 0), grab(0), go(0, 0, 1), drop_(0), go(0, -1, 0), grab(0), go(0, 1, -1), drop_(0), go(0, -3, 0), grab(0), go(0, 3, 0), drop_(0), graft(0), go(0, 1, 0), graft(0)];
    p.sol_arms = vec![(0, 3)];
    p.goals.push(Goal { shape: crate::plan::derive_shape(&p, &p.sol_arms, &ops, h(1, 0)), at: h(0, 0), count: 2 });
    p.solution = rep(2, &ops);
    p
}

fn fallow() -> Puzzle {
    let mut p = base("fallow", "FALLOW", 5, "Let it go back. Every fruit and leaf in the cold house returned to sap, and the sap left to winter. Nothing is lost that was not borrowed.", "FROST runs ripening backwards. Cut the pair apart first and put both halves on the ice.", 2, &[(0, 0)], &[2], &[RotL, RotR, Grab, Drop, Ext, Ret, Sever, Wait]);
    p.finale = Some("fallow".into());
    p.frost = vec![h(0, 1), h(-1, 1)];
    p.preset = vec![(0, 2)];
    feed(&mut p, Shape::line(&[Fruit, Leaf], 0), 1, 0);
    goal(&mut p, Shape::one(Sap), 0, 1, 3);
    goal(&mut p, Shape::one(Sap), -1, 1, 3);
    p.sol_arms = vec![(0, 2)];
    p.solution = rep(3, &[go(0, 1, 0), sever(0), grab(0), go(0, 0, 1), drop_(0), go(0, 2, 0), grab(0), go(0, -1, 1), drop_(0), wait(4)]);
    p
}

/// The free bench's board: every tool, every arm length, three mounts, and no orders.
pub fn sandbox_base() -> Puzzle {
    let mut p = base("sandbox", "THE FREE BENCH", 0, "No orders. Build what you like.", "", 3, &[(-2, 0), (2, 0), (0, -2)], &[1, 2, 3], &Instr::PALETTE);
    p.max_arms = 2;
    p
}
