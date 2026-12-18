//! Friends over TCP. The host runs the whole game and broadcasts snapshots
//! about 20 times a second; clients send their input every frame and render
//! what they are told. One port (7777 by default), no accounts.

use std::io;
use std::net::UdpSocket;

use dust_engine::net::turn::{connect_tcp, TcpAcceptor};
use dust_engine::net::NetConnection;
use serde::{Deserialize, Serialize};

use crate::sim::{Event, Sim, SimInput};

pub const PORT: u16 = 7777;

#[derive(Serialize, Deserialize)]
pub enum ClientMsg {
    Hello(String),
    Input(SimInput),
}

#[derive(Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome(usize),
    Snap(Box<Sim>),
}

/// Merges many frames of one remote player's input into one host step.
fn merge(acc: &mut SimInput, new: &SimInput) {
    acc.mv = new.mv;
    acc.run = new.run;
    acc.crouch = new.crouch;
    acc.abs_look = new.abs_look;
    acc.hat = new.hat;
    acc.color = new.color;
    acc.act |= new.act;
    acc.free |= new.free;
    acc.quack |= new.quack;
    acc.shove |= new.shove;
    acc.drop |= new.drop;
}

struct Peer {
    conn: NetConnection,
    player: usize,
    input: SimInput,
}

pub struct Host {
    acceptor: TcpAcceptor,
    peers: Vec<Peer>,
    snap_t: f32,
    pending: Vec<Event>,
}

impl Host {
    pub fn bind(port: u16) -> io::Result<Self> {
        Ok(Self { acceptor: TcpAcceptor::bind(port)?, peers: Vec::new(), snap_t: 0.0, pending: Vec::new() })
    }

    pub fn port(&self) -> u16 {
        self.acceptor.local_port().unwrap_or(PORT)
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    /// Accepts new friends, reads input, drops anyone who left.
    pub fn poll(&mut self, sim: &mut Sim) {
        for conn in self.acceptor.accept_new() {
            if sim.players.len() >= crate::sim::MAX_PLAYERS {
                log::info!("lobby full; refusing a connection");
                continue;
            }
            let idx = sim.add_player("FRIEND");
            let mut conn = conn;
            conn.send(&ServerMsg::Welcome(idx));
            self.peers.push(Peer { conn, player: idx, input: SimInput::default() });
        }
        for p in self.peers.iter_mut() {
            for m in p.conn.pump::<ClientMsg>() {
                match m {
                    ClientMsg::Hello(name) => sim.players[p.player].name = name.chars().take(14).collect(),
                    ClientMsg::Input(i) => merge(&mut p.input, &i),
                }
            }
            if p.conn.is_disconnected() {
                let pl = &mut sim.players[p.player];
                if pl.connected {
                    pl.connected = false;
                    pl.alive = false;
                }
            }
        }
    }

    /// One input per player this step. Index 0 is the host's own input.
    pub fn inputs(&mut self, local: SimInput, n: usize) -> Vec<SimInput> {
        let mut v = vec![SimInput::default(); n];
        v[0] = local;
        for p in self.peers.iter_mut() {
            if p.player < n {
                v[p.player] = p.input;
            }
            // One-shot actions are consumed; held state stays until the next message.
            p.input.act = false;
            p.input.free = false;
            p.input.quack = false;
            p.input.shove = false;
            p.input.drop = false;
        }
        v
    }

    pub fn note_events(&mut self, e: &[Event]) {
        self.pending.extend_from_slice(e);
    }

    pub fn broadcast(&mut self, sim: &Sim, dt: f32) {
        self.snap_t += dt;
        if self.snap_t < 0.05 {
            return;
        }
        self.snap_t = 0.0;
        let mut snap = sim.clone();
        snap.events = std::mem::take(&mut self.pending);
        let msg = ServerMsg::Snap(Box::new(snap));
        for p in self.peers.iter_mut() {
            p.conn.send(&msg);
        }
    }
}

pub struct Client {
    conn: NetConnection,
    pub me: Option<usize>,
    pub latest: Option<Sim>,
    pub fresh: bool,
}

impl Client {
    pub fn connect(addr: &str, name: &str) -> io::Result<Self> {
        let addr = if addr.contains(':') { addr.to_string() } else { format!("{addr}:{PORT}") };
        let mut conn = connect_tcp(&addr)?;
        conn.send(&ClientMsg::Hello(name.to_string()));
        Ok(Self { conn, me: None, latest: None, fresh: false })
    }

    pub fn send(&mut self, i: &SimInput) {
        self.conn.send(&ClientMsg::Input(*i));
    }

    pub fn poll(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for m in self.conn.pump::<ServerMsg>() {
            match m {
                ServerMsg::Welcome(i) => self.me = Some(i),
                ServerMsg::Snap(s) => {
                    events.extend(s.events.iter().copied());
                    self.latest = Some(*s);
                    self.fresh = true;
                }
            }
        }
        events
    }

    pub fn connected(&self) -> bool {
        !self.conn.is_disconnected()
    }
}

/// The address friends should type, best guess.
pub fn local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("8.8.8.8:80").map(|_| s)).and_then(|s| s.local_addr()).map(|a| a.ip().to_string()).unwrap_or_else(|_| "127.0.0.1".into())
}
