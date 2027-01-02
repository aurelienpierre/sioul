// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The name of the wireless network this computer is on, as NetworkManager
//! says it (Linux and the BSDs), to recognise one of the person's places
//! (`sioul_core::whereabouts`). Asked by the system's reading thread alone
//! (`power::each_reading`), on the connection it keeps, and only when a place
//! has a network; or once, when the person gives a place the network they are
//! on (`name_now`). Given to its caller and dropped: never kept, never written,
//! never in a log.

/// What NetworkManager answers of one property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Paths(Vec<String>),
    Text(String),
    Bytes(Vec<u8>),
}

/// NetworkManager's own object, and its name on the system's bus.
pub const MANAGER: (&str, &str) = ("/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager");

/// The name of the network under way, through `ask` (an object, an interface, a property): the
/// active connections, the first wireless one's device, its access point, the name it gives. Also
/// when a cable carries the traffic: the network heard says the place all the same. None without
/// one, for a name that is not text, and when nothing answers.
pub fn name_of(ask: &dyn Fn(&str, &str, &str) -> Option<Answer>) -> Option<String> {
    let paths = |object: &str, interface: &str, property: &str| match ask(object, interface, property) {
        Some(Answer::Paths(paths)) => paths,
        _ => Vec::new(),
    };
    let active = "org.freedesktop.NetworkManager.Connection.Active";
    paths(MANAGER.0, MANAGER.1, "ActiveConnections")
        .into_iter()
        .filter(|connection| ask(connection, active, "Type") == Some(Answer::Text("802-11-wireless".into())))
        .flat_map(|connection| paths(&connection, active, "Devices"))
        .flat_map(|device| paths(&device, "org.freedesktop.NetworkManager.Device.Wireless", "ActiveAccessPoint"))
        .filter(|point| point != "/")
        .find_map(|point| match ask(&point, "org.freedesktop.NetworkManager.AccessPoint", "Ssid") {
            Some(Answer::Bytes(name)) => String::from_utf8(name).ok().filter(|name| !name.is_empty()),
            _ => None,
        })
}

/// `name_of`, on a connection to the system's bus; each question given up after `limit`.
#[cfg(all(unix, not(any(target_os = "android", target_os = "macos"))))]
pub(crate) fn name_on(system: &dbus::blocking::Connection, limit: std::time::Duration) -> Option<String> {
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
    name_of(&|object, interface, property| {
        let object = system.with_proxy(MANAGER.1, object, limit);
        match property {
            "Type" => object.get::<String>(interface, property).ok().map(Answer::Text),
            "Ssid" => object.get::<Vec<u8>>(interface, property).ok().map(Answer::Bytes),
            "ActiveAccessPoint" => object.get::<dbus::Path<'static>>(interface, property).ok().map(|p| Answer::Paths(vec![p.to_string()])),
            _ => object.get::<Vec<dbus::Path<'static>>>(interface, property).ok().map(|all| Answer::Paths(all.iter().map(|p| p.to_string()).collect())),
        }
    })
}

/// The name of the network this computer is on, asked now on a connection of its own, by the
/// person's press alone (a place given the network they are on). Waits two seconds at most; never
/// on the window's thread. None without one, and on a system NetworkManager is not for.
pub fn name_now() -> Option<String> {
    #[cfg(all(unix, not(any(target_os = "android", target_os = "macos"))))]
    {
        let system: dbus::blocking::Connection = crate::bus::connect(&crate::bus::system_address()).ok()?.into();
        name_on(&system, std::time::Duration::from_secs(1))
    }
    #[cfg(not(all(unix, not(any(target_os = "android", target_os = "macos")))))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A NetworkManager that answers from a list.
    fn asked(answers: &[(&str, &str, Answer)]) -> Option<String> {
        name_of(&|object, _, property| answers.iter().find(|(o, p, _)| *o == object && *p == property).map(|(_, _, a)| a.clone()))
    }

    fn paths(all: &[&str]) -> Answer {
        Answer::Paths(all.iter().map(|p| (*p).to_string()).collect())
    }

    /// The wireless network's name, beside a cable and a tunnel; none for a cable alone, a radio on
    /// no network, a name that is not text, and when nothing answers.
    #[test]
    fn the_network_under_way_says_its_name() {
        let with = |access: &str, name: &[u8]| {
            asked(&[
                (MANAGER.0, "ActiveConnections", paths(&["/c/1", "/c/2"])),
                ("/c/1", "Type", Answer::Text("802-3-ethernet".into())),
                ("/c/1", "Devices", paths(&["/d/1"])),
                ("/c/2", "Type", Answer::Text("802-11-wireless".into())),
                ("/c/2", "Devices", paths(&["/d/2"])),
                ("/d/2", "ActiveAccessPoint", paths(&[access])),
                ("/a/1", "Ssid", Answer::Bytes(name.to_vec())),
            ])
        };
        assert_eq!(with("/a/1", "Démo 1".as_bytes()).as_deref(), Some("Démo 1"));
        assert_eq!(with("/", b"Demo"), None, "no access point");
        assert_eq!(with("/a/1", &[0xff, 0xfe]), None, "not text");
        assert_eq!(with("/a/1", b""), None, "a hidden name");
        assert_eq!(asked(&[(MANAGER.0, "ActiveConnections", paths(&["/c/1"])), ("/c/1", "Type", Answer::Text("802-3-ethernet".into()))]), None);
        assert_eq!(asked(&[]), None, "no NetworkManager");
    }
}
