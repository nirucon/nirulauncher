//! Native adapters for standalone iwd and ConnMan. No manager is started or replaced.
use super::*;

type Properties = HashMap<String, OwnedValue>;
type Interfaces = HashMap<String, Properties>;
type Objects = HashMap<OwnedObjectPath, Interfaces>;

const ACCESS_DENIED: &str = "org.freedesktop.DBus.Error.AccessDenied";

const IWD: &str = "net.connman.iwd";
const CM: &str = "net.connman";

fn strings(props: &Properties, name: &str) -> Vec<String> {
    props
        .get(name)
        .and_then(Value::as_strings)
        .unwrap_or_default()
}

/// A dictionary keyed by string or object path, as a map.
fn keyed<T>(value: Option<&Value>, each: impl Fn(&Value) -> T) -> HashMap<String, T> {
    value
        .and_then(Value::as_dict)
        .unwrap_or_default()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str()?.to_string(), each(v))))
        .collect()
}

fn iwd_objects(conn: &Connection) -> Result<Objects, String> {
    let reply = proxy(conn, IWD, "/", "org.freedesktop.DBus.ObjectManager")?
        .call("GetManagedObjects", vec![])
        .map_err(|e| format!("iwd discovery: {e}"))?;
    Ok(keyed(reply.get(0), |interfaces| {
        keyed(Some(interfaces), props_of)
    }))
}

/// An `a(oa{sv})` reply as (path, properties).
fn path_props(reply: &Message) -> Vec<(OwnedObjectPath, Properties)> {
    reply
        .get(0)
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| {
            let fields = item.as_struct()?;
            Some((
                fields.first()?.as_str()?.to_string(),
                props_of(fields.get(1)?),
            ))
        })
        .collect()
}

fn iwd_device(objects: &Objects, interface: &str) -> Result<OwnedObjectPath, String> {
    objects
        .iter()
        .find_map(|(path, interfaces)| {
            interfaces.get("net.connman.iwd.Device").and_then(|props| {
                (string_prop(props, "Name").as_deref() == Some(interface)).then(|| path.clone())
            })
        })
        .ok_or_else(|| format!("iwd does not own {interface}"))
}

fn technologies(conn: &Connection) -> Result<Vec<(OwnedObjectPath, Properties)>, String> {
    proxy(conn, CM, "/", "net.connman.Manager")?
        .call("GetTechnologies", vec![])
        .map(|m| path_props(&m))
        .map_err(|e| format!("ConnMan technologies: {e}"))
}

fn services(conn: &Connection) -> Result<Vec<(OwnedObjectPath, Properties)>, String> {
    proxy(conn, CM, "/", "net.connman.Manager")?
        .call("GetServices", vec![])
        .map(|m| path_props(&m))
        .map_err(|e| format!("ConnMan services: {e}"))
}

fn security(kind: &str) -> String {
    match kind {
        "open" | "none" => "Open",
        "psk" => "WPA2/WPA3",
        "sae" => "WPA3",
        "8021x" | "ieee8021x" => "Enterprise",
        "wep" => "WEP",
        "owe" => "OWE",
        _ => "Unknown",
    }
    .into()
}

pub(super) fn owns(interface: &str, manager: Manager) -> bool {
    let Ok(conn) = Connection::system() else {
        return false;
    };
    match manager {
        Manager::Iwd => iwd_objects(&conn)
            .and_then(|objects| iwd_device(&objects, interface))
            .is_ok(),
        Manager::ConnMan => services(&conn)
            .map(|items| {
                items.iter().any(|(_, props)| {
                    // ConnMan's Ethernet dictionary identifies the actual Wi-Fi device.
                    props
                        .get("Ethernet")
                        .map(props_of)
                        .and_then(|v| string_prop(&v, "Interface"))
                        .as_deref()
                        == Some(interface)
                })
            })
            .unwrap_or(false),
        _ => false,
    }
}

pub(super) fn snapshot(interface: &str, manager: Manager, scan: bool) -> Result<Snapshot, String> {
    let conn = Connection::system().map_err(|e| e.to_string())?;
    let mut snap = Snapshot {
        present: true,
        interface: interface.into(),
        manager: manager.label().into(),
        powered: true,
        ..Default::default()
    };
    match manager {
        Manager::Iwd => {
            let mut objects = iwd_objects(&conn)?;
            let device = iwd_device(&objects, interface)?;
            if scan {
                if let Err(error) = proxy(&conn, IWD, device.as_str(), "net.connman.iwd.Station")?
                    .call0("Scan", vec![])
                {
                    snap.error = format!("Scan: {error}");
                } else {
                    std::thread::sleep(Duration::from_millis(1000));
                }
                objects = iwd_objects(&conn)?;
            }
            if let Some(props) = objects
                .get(&device)
                .and_then(|v| v.get("net.connman.iwd.Device"))
            {
                snap.powered = bool_prop(props, "Powered").unwrap_or(false);
            }
            let ordered: Vec<(OwnedObjectPath, i16)> =
                proxy(&conn, IWD, device.as_str(), "net.connman.iwd.Station")?
                    .call("GetOrderedNetworks", vec![])
                    .ok()
                    .and_then(|m| {
                        Some(
                            m.get(0)?
                                .as_array()?
                                .iter()
                                .filter_map(|item| match item.as_struct()? {
                                    [Value::Path(path), Value::I16(dbm)] => {
                                        Some((path.clone(), *dbm))
                                    }
                                    _ => None,
                                })
                                .collect(),
                        )
                    })
                    .unwrap_or_default();
            for (path, interfaces) in &objects {
                let Some(props) = interfaces.get("net.connman.iwd.Network") else {
                    continue;
                };
                if !path.as_str().starts_with(&format!("{}/", device.as_str())) {
                    continue;
                }
                let Some(ssid) = string_prop(props, "Name") else {
                    continue;
                };
                let active = bool_prop(props, "Connected").unwrap_or(false);
                let signal = ordered
                    .iter()
                    .find(|(p, _)| p == path)
                    .map(|(_, dbm)| dbm_percent(i32::from(*dbm) / 100));
                let saved = path_prop(props, "KnownNetwork").is_some();
                let kind = security(&string_prop(props, "Type").unwrap_or_default());
                if active {
                    snap.connected = true;
                    snap.ssid = ssid.clone();
                    snap.signal = signal;
                    snap.security = kind.clone();
                }
                if saved {
                    snap.saved.push(ssid.clone());
                }
                snap.networks.push(Network {
                    ssid,
                    signal,
                    security: kind,
                    saved,
                    active,
                    ..Default::default()
                });
            }
            snap.detail = "Standalone iwd; IP/DNS remain with the existing configured owner".into();
        }
        Manager::ConnMan => {
            for (path, props) in technologies(&conn)? {
                if string_prop(&props, "Type").as_deref() != Some("wifi") {
                    continue;
                }
                snap.powered = bool_prop(&props, "Powered").unwrap_or(false);
                if scan {
                    if let Err(error) = proxy(&conn, CM, path.as_str(), "net.connman.Technology")?
                        .call0("Scan", vec![])
                    {
                        snap.error = format!("Scan: {error}");
                    }
                }
            }
            for (_, props) in services(&conn)? {
                if string_prop(&props, "Type").as_deref() != Some("wifi") {
                    continue;
                }
                let Some(ssid) = string_prop(&props, "Name") else {
                    continue;
                };
                let state = string_prop(&props, "State").unwrap_or_default();
                let active = matches!(state.as_str(), "ready" | "online");
                let saved = bool_prop(&props, "Favorite").unwrap_or(false);
                let signal = u8_prop(&props, "Strength");
                let kind = strings(&props, "Security")
                    .first()
                    .map(|s| security(s))
                    .unwrap_or_else(|| "Unknown".into());
                if active {
                    snap.connected = true;
                    snap.ssid = ssid.clone();
                    snap.security = kind.clone();
                    snap.signal = signal;
                }
                if saved {
                    snap.saved.push(ssid.clone());
                }
                snap.networks.push(Network {
                    ssid,
                    security: kind,
                    signal,
                    active,
                    saved,
                    ..Default::default()
                });
            }
            snap.detail = "ConnMan manages the connection and IP/DNS".into();
        }
        _ => return Err("not a native standalone backend".into()),
    }
    snap.state = if !snap.powered {
        "off"
    } else if snap.connected {
        "connected"
    } else {
        "disconnected"
    }
    .into();
    snap.networks.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then(b.signal.cmp(&a.signal))
            .then(a.ssid.cmp(&b.ssid))
    });
    Ok(snap)
}

struct IwdAgent {
    network: OwnedObjectPath,
    password: String,
}

/// `net.connman.iwd.Agent`, answered while this process waits for Connect.
impl IwdAgent {
    const INTERFACE: &'static str = "net.connman.iwd.Agent";

    fn request_passphrase(&self, network: &str) -> Result<String, String> {
        if network != self.network || self.password.is_empty() {
            return Err("No secret for this network".into());
        }
        Ok(self.password.clone())
    }

    fn answer(&self, call: &Message) -> Message {
        match call.member.as_deref() {
            Some("RequestPassphrase") => {
                match self.request_passphrase(call.str(0).unwrap_or_default()) {
                    Ok(secret) => Message::method_return(call).arg(secret.as_str()),
                    Err(e) => Message::error(call, ACCESS_DENIED, &e),
                }
            }
            Some("Cancel" | "Release") => Message::method_return(call),
            _ => unknown_method(call),
        }
    }
}

struct ConnManAgent {
    service: OwnedObjectPath,
    password: String,
}

/// `net.connman.Agent`, answered while this process waits for Connect.
impl ConnManAgent {
    const INTERFACE: &'static str = "net.connman.Agent";

    fn request_input(&self, service: &str, fields: &Properties) -> Result<Properties, String> {
        if service != self.service || self.password.is_empty() || !fields.contains_key("Passphrase")
        {
            return Err("Use an existing authenticated profile for this method".into());
        }
        let mut reply = HashMap::new();
        reply.insert("Passphrase".into(), ov_string(&self.password));
        Ok(reply)
    }

    fn answer(&self, call: &Message) -> Message {
        match call.member.as_deref() {
            Some("RequestInput") => {
                let fields = call.get(1).map(props_of).unwrap_or_default();
                match self.request_input(call.str(0).unwrap_or_default(), &fields) {
                    Ok(reply) => Message::method_return(call)
                        .arg(Value::dict_sv(reply.into_iter().collect())),
                    Err(e) => Message::error(call, ACCESS_DENIED, &e),
                }
            }
            Some("ReportError" | "Cancel" | "Release") => Message::method_return(call),
            _ => unknown_method(call),
        }
    }
}

fn unknown_method(call: &Message) -> Message {
    Message::error(
        call,
        "org.freedesktop.DBus.Error.UnknownMethod",
        "No such method on the Wi-Fi agent",
    )
}

/// Answers calls to the agent object at `path` on `interface`; any other
/// call to this connection is refused, so the caller is never left waiting.
fn agent_server<'a>(
    path: &'a str,
    interface: &'a str,
    answer: impl Fn(&Message) -> Message + 'a,
) -> impl Fn(&Message) -> Option<Message> + 'a {
    move |call| {
        if call.path.as_deref() == Some(path)
            && call.interface.as_deref().is_none_or(|i| i == interface)
        {
            Some(answer(call))
        } else {
            Some(unknown_method(call))
        }
    }
}

pub(super) fn connect(
    interface: &str,
    manager: Manager,
    ssid: &str,
    password: &str,
) -> Result<(), String> {
    let conn = Connection::system().map_err(|e| e.to_string())?;
    let agent = format!("/org/niru/WifiAgent/{}", std::process::id());
    let agent_path = object(&agent);
    match manager {
        Manager::Iwd => {
            let objects = iwd_objects(&conn)?;
            let device = iwd_device(&objects, interface)?;
            let network = objects
                .iter()
                .find_map(|(path, interfaces)| {
                    interfaces
                        .get("net.connman.iwd.Network")
                        .filter(|props| {
                            path.as_str().starts_with(&format!("{}/", device.as_str()))
                                && string_prop(props, "Name").as_deref() == Some(ssid)
                        })
                        .map(|_| path.clone())
                })
                .ok_or("network not found; refresh the list")?;
            let iwd_agent = IwdAgent {
                network: network.clone(),
                password: password.into(),
            };
            if !password.is_empty() {
                proxy(
                    &conn,
                    IWD,
                    "/net/connman/iwd",
                    "net.connman.iwd.AgentManager",
                )?
                .call0("RegisterAgent", vec![agent_path.clone()])
                .map_err(|e| e.to_string())?;
            }
            let serve = agent_server(&agent, IwdAgent::INTERFACE, |call| iwd_agent.answer(call));
            let result = conn
                .call_serving(
                    Message::method_call(
                        IWD,
                        network.as_str(),
                        "net.connman.iwd.Network",
                        "Connect",
                    ),
                    &serve,
                )
                .map(|_| ())
                .map_err(|e| format!("iwd connect: {e}"));
            if !password.is_empty() {
                let _ = proxy(
                    &conn,
                    IWD,
                    "/net/connman/iwd",
                    "net.connman.iwd.AgentManager",
                )?
                .call0("UnregisterAgent", vec![agent_path]);
            }
            result
        }
        Manager::ConnMan => {
            let service = services(&conn)?
                .into_iter()
                .find(|(_, props)| {
                    string_prop(props, "Type").as_deref() == Some("wifi")
                        && string_prop(props, "Name").as_deref() == Some(ssid)
                })
                .map(|(path, _)| path)
                .ok_or("network not found; refresh the list")?;
            let cm_agent = ConnManAgent {
                service: service.clone(),
                password: password.into(),
            };
            if !password.is_empty() {
                proxy(&conn, CM, "/", "net.connman.Manager")?
                    .call0("RegisterAgent", vec![agent_path.clone()])
                    .map_err(|e| e.to_string())?;
            }
            let serve = agent_server(&agent, ConnManAgent::INTERFACE, |call| {
                cm_agent.answer(call)
            });
            let result = conn
                .call_serving(
                    Message::method_call(CM, service.as_str(), "net.connman.Service", "Connect"),
                    &serve,
                )
                .map(|_| ())
                .map_err(|e| format!("ConnMan connect: {e}"));
            if !password.is_empty() {
                let _ = proxy(&conn, CM, "/", "net.connman.Manager")?
                    .call0("UnregisterAgent", vec![agent_path]);
            }
            result
        }
        _ => Err("not a native standalone backend".into()),
    }
}

pub(super) fn control(
    interface: &str,
    manager: Manager,
    action: &str,
    ssid: Option<&str>,
) -> Result<(), String> {
    let conn = Connection::system().map_err(|e| e.to_string())?;
    match manager {
        Manager::Iwd => {
            let objects = iwd_objects(&conn)?;
            let device = iwd_device(&objects, interface)?;
            match action {
                "on" | "off" => proxy(&conn, IWD, device.as_str(), "net.connman.iwd.Device")?
                    .set_property("Powered", action == "on")
                    .map_err(|e| e.to_string()),
                "disconnect" => proxy(&conn, IWD, device.as_str(), "net.connman.iwd.Station")?
                    .call0("Disconnect", vec![])
                    .map_err(|e| e.to_string()),
                "forget" => {
                    let known = objects
                        .iter()
                        .find_map(|(path, interfaces)| {
                            interfaces
                                .get("net.connman.iwd.KnownNetwork")
                                .filter(|props| string_prop(props, "Name").as_deref() == ssid)
                                .map(|_| path.clone())
                        })
                        .ok_or("saved network no longer exists")?;
                    let operation =
                        proxy(&conn, IWD, known.as_str(), "net.connman.iwd.KnownNetwork")?
                            .call0("Forget", vec![])
                            .map_err(|e| e.to_string());
                    operation
                }
                _ => Err("unsupported iwd operation".into()),
            }
        }
        Manager::ConnMan => {
            if matches!(action, "on" | "off") {
                let path = technologies(&conn)?
                    .into_iter()
                    .find(|(_, props)| string_prop(props, "Type").as_deref() == Some("wifi"))
                    .map(|(path, _)| path)
                    .ok_or("no ConnMan Wi-Fi technology")?;
                let operation = proxy(&conn, CM, path.as_str(), "net.connman.Technology")?
                    .call0(
                        "SetProperty",
                        vec![
                            Value::from("Powered"),
                            Value::variant(Value::Bool(action == "on")),
                        ],
                    )
                    .map_err(|e| e.to_string());
                operation
            } else {
                let path = services(&conn)?
                    .into_iter()
                    .find(|(_, props)| {
                        string_prop(props, "Type").as_deref() == Some("wifi")
                            && if action == "forget" {
                                string_prop(props, "Name").as_deref() == ssid
                            } else {
                                matches!(
                                    string_prop(props, "State").as_deref(),
                                    Some("ready" | "online" | "association" | "configuration")
                                )
                            }
                    })
                    .map(|(path, _)| path)
                    .ok_or("no matching ConnMan service")?;
                let operation = proxy(&conn, CM, path.as_str(), "net.connman.Service")?
                    .call0(
                        if action == "forget" {
                            "Remove"
                        } else {
                            "Disconnect"
                        },
                        vec![],
                    )
                    .map_err(|e| e.to_string());
                operation
            }
        }
        _ => Err("not a native standalone backend".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_security_labels_do_not_downgrade_enterprise_or_wep() {
        assert_eq!(security("8021x"), "Enterprise");
        assert_eq!(security("wep"), "WEP");
        assert_eq!(security("sae"), "WPA3");
    }
    #[test]
    fn agents_refuse_other_networks_and_missing_authentication_fields() {
        let network = "/network/one".to_string();
        let other = "/network/two";
        let iwd = IwdAgent {
            network: network.clone(),
            password: "synthetic-only".into(),
        };
        assert!(iwd.request_passphrase(other).is_err());
        assert_eq!(iwd.request_passphrase(&network).unwrap(), "synthetic-only");
        let cm = ConnManAgent {
            service: network.clone(),
            password: "synthetic-only".into(),
        };
        assert!(cm.request_input(other, &HashMap::new()).is_err());
        assert!(cm.request_input(&network, &HashMap::new()).is_err());
    }

    #[test]
    fn agents_answer_on_the_wire() {
        let agent = "/org/niru/WifiAgent/1";
        let iwd = IwdAgent {
            network: "/net/1".into(),
            password: "synthetic-only".into(),
        };
        let serve = agent_server(agent, IwdAgent::INTERFACE, |c| iwd.answer(c));
        let call = Message::method_call(":1.1", agent, IwdAgent::INTERFACE, "RequestPassphrase")
            .arg(Value::path("/net/1"));
        let reply = serve(&call).unwrap();
        assert_eq!(reply.kind, nirudbus::METHOD_RETURN);
        assert_eq!(reply.str(0), Some("synthetic-only"));
        let wrong = Message::method_call(":1.1", agent, IwdAgent::INTERFACE, "RequestPassphrase")
            .arg(Value::path("/net/2"));
        assert_eq!(
            serve(&wrong).unwrap().error_name.as_deref(),
            Some(ACCESS_DENIED)
        );
        let elsewhere = Message::method_call(":1.1", "/other", IwdAgent::INTERFACE, "Release");
        assert_eq!(serve(&elsewhere).unwrap().kind, nirudbus::ERROR);

        let cm = ConnManAgent {
            service: "/svc/1".into(),
            password: "synthetic-only".into(),
        };
        let serve = agent_server(agent, ConnManAgent::INTERFACE, |c| cm.answer(c));
        let fields = Value::dict_sv(vec![(
            "Passphrase".into(),
            Value::dict_sv(vec![("Type".into(), Value::from("psk"))]),
        )]);
        let call = Message::method_call(":1.1", agent, ConnManAgent::INTERFACE, "RequestInput")
            .arg(Value::path("/svc/1"))
            .arg(fields);
        let reply = serve(&call).unwrap();
        assert_eq!(reply.signature(), "a{sv}");
        assert_eq!(
            reply.get(0).unwrap().get("Passphrase").unwrap().as_str(),
            Some("synthetic-only")
        );
        // The reply is well-formed on the wire.
        let back = Message::decode(&reply.encode(5)).unwrap();
        assert_eq!(back.signature(), "a{sv}");
    }
}
