//! O bloqueio de quem insiste depois de recusado (o `block_after` do servidor).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Os endereços lembrados ao mesmo tempo; passando disso, saem os que não estão bloqueados.
const ENTRIES: usize = 10_000;

/// As recusas de um endereço.
#[derive(Clone, Copy)]
struct Refused {
    since: Instant,
    count: u32,
    /// Até quando está bloqueado.
    until: Option<Instant>,
}

pub(crate) struct Guard {
    after: u32,
    window: Duration,
    time: Duration,
    seen: Mutex<HashMap<IpAddr, Refused>>,
}

/// De quem são as recusas: num IPv6, a rede, porque um computador só tem um /64 inteiro para trocar
/// de endereço a cada pedido.
fn who(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => Ipv6Addr::from(u128::from(v6) >> 64 << 64).into(),
        v4 => v4,
    }
}

impl Guard {
    /// `None`: ninguém é bloqueado.
    pub fn new(after: u32, window: u32, time: u32) -> Option<Guard> {
        (after > 0).then(|| Guard { after, window: Duration::from_millis(window.into()), time: Duration::from_millis(time.into()), seen: Mutex::default() })
    }

    fn seen(&self) -> MutexGuard<'_, HashMap<IpAddr, Refused>> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Quanto falta para o endereço ser solto; `None`: não está bloqueado.
    pub fn blocked(&self, ip: IpAddr) -> Option<Duration> {
        let until = self.seen().get(&who(ip))?.until?;
        until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())
    }

    /// Conta uma recusa. `Some`: esta bloqueou o endereço, e este é o nome dele.
    pub fn refused(&self, ip: IpAddr) -> Option<String> {
        let (ip, now) = (who(ip), Instant::now());
        let mut seen = self.seen();
        if seen.len() >= ENTRIES && !seen.contains_key(&ip) {
            let blocked = |r: &Refused| r.until.is_some_and(|u| u > now);
            seen.retain(|_, r| blocked(r) || r.until.is_none() && now.duration_since(r.since) < self.window);
            if seen.len() >= ENTRIES {
                seen.retain(|_, r| blocked(r));
            }
            // Só bloqueados: soltar um para lembrar de outro ajudaria quem ataca de muitos lugares.
            if seen.len() >= ENTRIES {
                return None;
            }
        }
        let r = seen.entry(ip).or_insert(Refused { since: now, count: 0, until: None });
        if r.until.is_some_and(|u| u > now) {
            // Um pedido que já estava em andamento quando o endereço foi bloqueado.
            return None;
        }
        if r.until.is_some() || now.duration_since(r.since) >= self.window {
            *r = Refused { since: now, count: 0, until: None };
        }
        r.count += 1;
        if r.count < self.after {
            return None;
        }
        r.until = Some(now + self.time);
        Some(name(ip))
    }

    /// Os bloqueados agora.
    pub fn list(&self) -> Vec<String> {
        let now = Instant::now();
        let mut all: Vec<IpAddr> = self.seen().iter().filter(|(_, r)| r.until.is_some_and(|u| u > now)).map(|(ip, _)| *ip).collect();
        all.sort();
        all.into_iter().map(name).collect()
    }

    /// Solta um endereço; `false`: não estava bloqueado.
    pub fn unblock(&self, ip: IpAddr) -> bool {
        self.seen().remove(&who(ip)).is_some_and(|r| r.until.is_some_and(|u| u > Instant::now()))
    }
}

fn name(ip: IpAddr) -> String {
    if ip.is_ipv6() { format!("{ip}/64") } else { ip.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_insists_is_blocked_for_a_while() {
        assert!(Guard::new(0, 1, 1).is_none());
        let g = Guard::new(3, 60_000, 80).unwrap();
        let ip = |t: &str| t.parse::<IpAddr>().unwrap();
        assert_eq!((g.refused(ip("1.1.1.1")), g.refused(ip("1.1.1.1")), g.blocked(ip("1.1.1.1"))), (None, None, None));
        assert_eq!(g.refused(ip("::ffff:1.1.1.1")).as_deref(), Some("1.1.1.1"));
        assert!(g.blocked(ip("1.1.1.1")).is_some() && g.blocked(ip("1.1.1.2")).is_none());
        assert_eq!(g.refused(ip("1.1.1.1")), None, "já bloqueado");
        std::thread::sleep(Duration::from_millis(100));
        assert!(g.blocked(ip("1.1.1.1")).is_none() && g.list().is_empty());
        assert_eq!(g.refused(ip("1.1.1.1")), None, "recomeça a contar");

        // Num IPv6, a rede.
        assert_eq!((g.refused(ip("2001:db8::1")), g.refused(ip("2001:db8::2"))), (None, None));
        assert_eq!(g.refused(ip("2001:db8::ffff:3")).as_deref(), Some("2001:db8::/64"));
        assert_eq!(g.list(), ["2001:db8::/64"]);
        assert!(g.blocked(ip("2001:db8::9")).is_some() && g.blocked(ip("2001:db8:0:1::1")).is_none());
        assert!(g.unblock(ip("2001:db8::7")) && !g.unblock(ip("2001:db8::7")) && g.blocked(ip("2001:db8::1")).is_none());

        // A janela passou: as de antes não contam.
        let g = Guard::new(2, 50, 60_000).unwrap();
        g.refused(ip("1.1.1.1"));
        std::thread::sleep(Duration::from_millis(70));
        assert_eq!(g.refused(ip("1.1.1.1")), None);
        assert!(g.refused(ip("1.1.1.1")).is_some());
    }

    #[test]
    fn a_flood_of_addresses_does_not_free_the_blocked() {
        let g = Guard::new(2, 60_000, 60_000).unwrap();
        let bad: IpAddr = "9.9.9.9".parse().unwrap();
        g.refused(bad);
        g.refused(bad);
        for n in 0..25_000u32 {
            g.refused(IpAddr::V4((0x0a00_0000 + n).into()));
        }
        assert!(g.blocked(bad).is_some() && g.seen().len() <= ENTRIES);
    }
}
