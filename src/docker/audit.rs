use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::collections::HashMap;
use bollard::Docker;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp: String,
    pub host_id: String,
    pub container_id: String,
    pub container_name: String,
    pub category: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerSnapshot {
    pub name: String,
    pub image: String,
    pub env: Vec<(String, String)>,
    pub ports: Vec<String>,
    pub restart_policy: String,
}

#[derive(Debug, Clone, Copy)]
pub enum ExportFormat { Markdown, Json, Csv }

pub async fn inspect_snapshot(docker:&Docker,id:&str)->Result<ContainerSnapshot,String>{
    let inspect=docker.inspect_container(id,None::<bollard::container::InspectContainerOptions>).await.map_err(|e|format!("Could not inspect container for audit: {e}"))?;
    let name=inspect.name.unwrap_or_default().trim_start_matches('/').to_string();
    let config=inspect.config.unwrap_or_default();
    let mut env:Vec<(String,String)>=config.env.unwrap_or_default().into_iter().map(|item|{let (key,value)=item.split_once('=').unwrap_or((&item,""));(key.to_string(),value.to_string())}).collect();
    env.sort_by(|a,b|a.0.cmp(&b.0));
    let host=inspect.host_config.unwrap_or_default();
    let mut ports:Vec<String>=host.port_bindings.unwrap_or_default().into_iter().flat_map(|(container,bindings)|bindings.unwrap_or_default().into_iter().map(move |binding|format!("{}:{}:{}",binding.host_ip.unwrap_or_default(),binding.host_port.unwrap_or_default(),container))).collect();
    ports.sort();
    let policy=host.restart_policy.map(|p|format!("{:?}:{}",p.name.map(|name|format!("{name:?}")).unwrap_or_else(||"no".into()),p.maximum_retry_count.unwrap_or_default())).unwrap_or_else(||"no:0".into());
    Ok(ContainerSnapshot{name,image:config.image.unwrap_or_default(),env,ports,restart_policy:policy})
}

pub async fn snapshot_containers(docker:&Docker,containers:Vec<(String,String)>)->Vec<(String,String,ContainerSnapshot)>{
    let mut snapshots=Vec::new();
    for (id,name) in containers { if let Ok(snapshot)=inspect_snapshot(docker,&id).await { snapshots.push((id,if name.is_empty(){snapshot.name.clone()}else{name},snapshot)); } }
    snapshots
}

pub fn snapshot_changes(before:&ContainerSnapshot,after:&ContainerSnapshot)->Vec<String>{
    let mut changes=Vec::new();
    if before.image!=after.image {changes.push(format!("Image changed: {} → {}",before.image,after.image));}
    if before.name!=after.name {changes.push(format!("Name changed: {} → {}",before.name,after.name));}
    let old:HashMap<&str,&str>=before.env.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();let new:HashMap<&str,&str>=after.env.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();
    let keys:std::collections::BTreeSet<&str>=old.keys().chain(new.keys()).copied().collect();
    for key in keys {if old.get(key)!=new.get(key){changes.push(format!("Environment variable {key} changed (value redacted)"));}}
    if before.ports!=after.ports {changes.push(format!("Published ports changed: [{}] → [{}]",before.ports.join(", "),after.ports.join(", ")));}
    if before.restart_policy!=after.restart_policy {changes.push(format!("Restart policy changed: {} → {}",before.restart_policy,after.restart_policy));}
    changes
}

pub fn file_path(host_id: &str) -> PathBuf {
    let base=directories::ProjectDirs::from("io","dockforge","dockforge")
        .map(|dirs|dirs.data_dir().to_path_buf()).unwrap_or_else(||PathBuf::from("dockforge-data"));
    base.join("audit").join(format!("{}.jsonl",sanitize(host_id)))
}

pub fn load(host_id: &str) -> Result<Vec<AuditEntry>,String> {
    let path=file_path(host_id);
    let content=match std::fs::read_to_string(path) {Ok(v)=>v,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(Vec::new()),Err(e)=>return Err(format!("Could not read audit history: {e}"))};
    Ok(content.lines().filter_map(|line|serde_json::from_str(line).ok()).collect())
}

pub fn append(entry: &AuditEntry) -> Result<(),String> {
    let path=file_path(&entry.host_id);
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent).map_err(|e|format!("Could not create audit directory: {e}"))?;}
    let mut line=serde_json::to_string(entry).map_err(|e|format!("Could not encode audit entry: {e}"))?;
    line.push('\n');
    use std::io::Write;
    std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f|f.write_all(line.as_bytes())).map_err(|e|format!("Could not save audit entry: {e}"))
}

pub fn make_entry(host_id:&str,container_id:&str,container_name:&str,category:&str,summary:&str)->AuditEntry {
    AuditEntry {timestamp:chrono::Utc::now().to_rfc3339(),host_id:host_id.into(),container_id:container_id.into(),container_name:container_name.into(),category:category.into(),summary:summary.into()}
}

pub fn export(entries:&[AuditEntry],format:ExportFormat)->String {
    match format {
        ExportFormat::Json=>serde_json::to_string_pretty(entries).unwrap_or_else(|_|"[]".into()),
        ExportFormat::Markdown=>{
            let mut out=String::from("# DockForge Container Audit\n\n| Time (UTC) | Container | Category | Change |\n|---|---|---|---|\n");
            for e in entries {out.push_str(&format!("| {} | {} ({}) | {} | {} |\n",escape_md(&e.timestamp),escape_md(&e.container_name),escape_md(&short_id(&e.container_id)),escape_md(&e.category),escape_md(&e.summary)));} out
        }
        ExportFormat::Csv=>{
            let mut out=String::from("timestamp,container_name,container_id,category,summary\n");
            for e in entries {out.push_str(&[&e.timestamp,&e.container_name,&e.container_id,&e.category,&e.summary].iter().map(|v|csv(v)).collect::<Vec<_>>().join(","));out.push('\n');} out
        }
    }
}

pub fn report_path(host_id:&str,format:ExportFormat)->PathBuf {
    let ext=match format{ExportFormat::Markdown=>"md",ExportFormat::Json=>"json",ExportFormat::Csv=>"csv"};
    file_path(host_id).with_file_name(format!("{}-report-{}.{}",sanitize(host_id),chrono::Utc::now().format("%Y%m%d-%H%M%S"),ext))
}

fn short_id(value:&str)->&str{&value[..value.len().min(12)]}
fn csv(value:&str)->String{format!("\"{}\"",value.replace('"',"\"\""))}
fn escape_md(value:&str)->String{value.replace('|',"\\|").replace('\n'," ")}
fn sanitize(value:&str)->String{value.chars().map(|c|if c.is_ascii_alphanumeric()||c=='-'||c=='_' {c}else{'_'}).collect()}
