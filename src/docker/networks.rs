use bollard::Docker;
use bollard::models::{EndpointIpamConfig, EndpointSettings, Ipam, IpamConfig};
use bollard::network::{
    ConnectNetworkOptions, CreateNetworkOptions, DisconnectNetworkOptions, InspectNetworkOptions,
    ListNetworksOptions, PruneNetworksOptions,
};
use std::collections::HashMap;

pub const DRIVERS: [&str; 6] = ["bridge", "overlay", "macvlan", "ipvlan", "host", "none"];

#[derive(Debug, Clone)]
pub struct NetworkMember {
    pub container_id: String,
    pub name: String,
    pub ipv4: String,
    pub ipv6: String,
}

#[derive(Debug, Clone)]
pub struct NetworkInfo {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub scope: String,
    pub subnet: String,
    pub gateway: String,
    pub ip_range: String,
    pub ipv6: bool,
    pub internal: bool,
    pub attachable: bool,
    pub members: Vec<NetworkMember>,
}

impl NetworkInfo {
    pub fn is_builtin(&self) -> bool {
        matches!(self.name.as_str(), "bridge" | "host" | "none")
    }
}

#[derive(Debug, Clone, Default)]
pub struct NetworkSpec {
    pub name: String,
    pub driver: String,
    pub subnet: String,
    pub gateway: String,
    pub ip_range: String,
    pub ipv6: bool,
    pub internal: bool,
    pub attachable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ConnectSpec {
    pub network_id: String,
    pub container: String,
    pub ipv4: String,
    pub aliases: String,
}

pub async fn list(docker: &Docker) -> Result<Vec<NetworkInfo>, String> {
    let networks = docker
        .list_networks(Some(ListNetworksOptions::<String> {
            filters: HashMap::new(),
        }))
        .await
        .map_err(|e| format!("Failed to list networks: {e}"))?;

    let mut result: Vec<NetworkInfo> = Vec::with_capacity(networks.len());
    for listed in networks {
        // Some Docker daemons omit the connected `Containers` map from the list
        // endpoint. Inspect each network so members and IPAM data are complete.
        let network = match listed.id.clone() {
            Some(id) if !id.is_empty() => docker
                .inspect_network(&id, None::<InspectNetworkOptions<String>>)
                .await
                .unwrap_or(listed),
            _ => listed,
        };

        let ipam_config = network
            .ipam
            .as_ref()
            .and_then(|ipam| ipam.config.as_ref())
            .and_then(|configs| configs.first());

        let mut members: Vec<NetworkMember> = network
            .containers
            .unwrap_or_default()
            .into_iter()
            .map(|(id, container)| NetworkMember {
                container_id: id,
                name: container
                    .name
                    .unwrap_or_else(|| "unnamed".to_string())
                    .trim_start_matches('/')
                    .to_string(),
                ipv4: container.ipv4_address.unwrap_or_default(),
                ipv6: container.ipv6_address.unwrap_or_default(),
            })
            .collect();
        members.sort_by(|a, b| a.name.cmp(&b.name));

        result.push(NetworkInfo {
            id: network.id.unwrap_or_default(),
            name: network.name.unwrap_or_else(|| "unnamed".to_string()),
            driver: network.driver.unwrap_or_else(|| "unknown".to_string()),
            scope: network.scope.unwrap_or_else(|| "local".to_string()),
            subnet: ipam_config
                .and_then(|c| c.subnet.clone())
                .unwrap_or_default(),
            gateway: ipam_config
                .and_then(|c| c.gateway.clone())
                .unwrap_or_default(),
            ip_range: ipam_config
                .and_then(|c| c.ip_range.clone())
                .unwrap_or_default(),
            ipv6: network.enable_ipv6.unwrap_or(false),
            internal: network.internal.unwrap_or(false),
            attachable: network.attachable.unwrap_or(false),
            members,
        });
    }

    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

pub async fn create(docker: &Docker, spec: &NetworkSpec) -> Result<String, String> {
    let name = spec.name.trim();
    if name.is_empty() {
        return Err("Network name is required.".to_string());
    }
    let driver = if spec.driver.trim().is_empty() {
        "bridge"
    } else {
        spec.driver.trim()
    };

    let mut ipam_configs = Vec::new();
    if !spec.subnet.trim().is_empty()
        || !spec.gateway.trim().is_empty()
        || !spec.ip_range.trim().is_empty()
    {
        ipam_configs.push(IpamConfig {
            subnet: non_empty(&spec.subnet),
            gateway: non_empty(&spec.gateway),
            ip_range: non_empty(&spec.ip_range),
            auxiliary_addresses: None,
        });
    }

    let ipam = Ipam {
        driver: Some("default".to_string()),
        config: if ipam_configs.is_empty() {
            None
        } else {
            Some(ipam_configs)
        },
        options: None,
    };

    let response = docker
        .create_network(CreateNetworkOptions::<String> {
            name: name.to_string(),
            check_duplicate: true,
            driver: driver.to_string(),
            internal: spec.internal,
            attachable: spec.attachable,
            ingress: false,
            ipam,
            enable_ipv6: spec.ipv6,
            options: HashMap::new(),
            labels: HashMap::new(),
        })
        .await
        .map_err(|e| format!("Failed to create network: {e}"))?;

    Ok(response.id)
}

pub async fn remove(docker: &Docker, network_id: &str) -> Result<(), String> {
    docker
        .remove_network(network_id)
        .await
        .map_err(|e| format!("Failed to remove network: {e}"))
}

pub async fn connect(docker: &Docker, spec: &ConnectSpec) -> Result<(), String> {
    let container = spec.container.trim();
    if container.is_empty() {
        return Err("Enter a container name or ID to connect.".to_string());
    }

    let aliases: Vec<String> = spec
        .aliases
        .split(',')
        .map(str::trim)
        .filter(|alias| !alias.is_empty())
        .map(str::to_string)
        .collect();

    let ipv4 = non_empty(&spec.ipv4);
    let ipam_config = if ipv4.is_some() {
        Some(EndpointIpamConfig {
            ipv4_address: ipv4,
            ipv6_address: None,
            link_local_ips: None,
        })
    } else {
        None
    };

    let endpoint_config = EndpointSettings {
        ipam_config,
        aliases: if aliases.is_empty() {
            None
        } else {
            Some(aliases)
        },
        ..Default::default()
    };

    docker
        .connect_network(
            &spec.network_id,
            ConnectNetworkOptions::<String> {
                container: container.to_string(),
                endpoint_config,
            },
        )
        .await
        .map_err(|e| format!("Failed to connect container: {e}"))
}

pub async fn disconnect(
    docker: &Docker,
    network_id: &str,
    container: &str,
    force: bool,
) -> Result<(), String> {
    docker
        .disconnect_network(
            network_id,
            DisconnectNetworkOptions::<String> {
                container: container.to_string(),
                force,
            },
        )
        .await
        .map_err(|e| format!("Failed to disconnect container: {e}"))
}

pub async fn prune(docker: &Docker) -> Result<usize, String> {
    let response = docker
        .prune_networks(Some(PruneNetworksOptions::<String> {
            filters: HashMap::new(),
        }))
        .await
        .map_err(|e| format!("Failed to prune networks: {e}"))?;

    Ok(response.networks_deleted.map(|items| items.len()).unwrap_or(0))
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
