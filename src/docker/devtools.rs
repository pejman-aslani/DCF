use crate::config::{DockerEndpoint,HostProfile};
use std::path::{Path,PathBuf};
use tokio::process::Command;

#[derive(Debug,Clone,Copy)] pub enum ComposeAction{Up,Down,Ps,Logs}

fn compose_file(dir:&Path)->Result<PathBuf,String>{
    for candidate in ["compose.yaml","compose.yml","docker-compose.yaml","docker-compose.yml"] {let path=dir.join(candidate);if path.is_file(){return Ok(path)}}
    Err("No compose.yaml, compose.yml, or docker-compose.yml was found in this project directory.".into())
}

fn endpoint_args(host:&HostProfile)->Vec<String>{
    let mut args=Vec::new();
    match &host.endpoint {
        DockerEndpoint::LocalSocket{path}=>{
            #[cfg(windows)]
            args.extend(["--host".into(),format!("npipe://{}",path.display().to_string().replace('\\',"/"))]);
            #[cfg(not(windows))]
            args.extend(["--host".into(),format!("unix://{}",path.display())]);
        }
        DockerEndpoint::Tcp{url}=>args.extend(["--host".into(),url.clone()]),
        DockerEndpoint::Tls{url,ca_path,cert_path,key_path}=>{args.extend(["--host".into(),url.clone(),"--tlsverify".into(),"--tlscacert".into(),ca_path.display().to_string(),"--tlscert".into(),cert_path.display().to_string(),"--tlskey".into(),key_path.display().to_string()]);}
        DockerEndpoint::Ssh{user,host,port,..}=>args.extend(["--host".into(),format!("ssh://{user}@{host}:{port}")]),
    }
    args
}

async fn run_docker(host:&HostProfile,args:Vec<String>)->Result<String,String>{
    let output=Command::new("docker").args(endpoint_args(host)).args(args).output().await.map_err(|e|format!("Could not run Docker CLI: {e}"))?;
    let stdout=String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success(){Ok(if stdout.is_empty(){"Docker command completed.".into()}else{stdout})}
    else {let stderr=String::from_utf8_lossy(&output.stderr).trim().to_string();Err(if stderr.is_empty(){format!("Docker command failed: {stdout}")}else{stderr})}
}

pub async fn compose(host:HostProfile,project_dir:String,action:ComposeAction)->Result<String,String>{
    let dir=PathBuf::from(project_dir.trim()).canonicalize().map_err(|e|format!("Invalid project directory: {e}"))?;
    let file=compose_file(&dir)?;
    let mut args=vec!["compose".into(),"-f".into(),file.display().to_string()];
    match action{ComposeAction::Up=>args.extend(["up".into(),"-d".into()]),ComposeAction::Down=>args.push("down".into()),ComposeAction::Ps=>args.push("ps".into()),ComposeAction::Logs=>args.extend(["logs".into(),"--tail".into(),"100".into()])}
    run_docker(&host,args).await
}

pub async fn prune_build_cache(host:HostProfile)->Result<String,String>{run_docker(&host,vec!["builder".into(),"prune".into(),"--force".into()]).await}

pub fn parse_env(content:&str)->Vec<(String,String)>{
    content.lines().filter_map(|line|{let line=line.trim();if line.is_empty()||line.starts_with('#'){return None;}let (key,value)=line.split_once('=')?;let key=key.trim();if key.is_empty(){return None;}Some((key.to_string(),value.trim().trim_matches(['\'','"']).to_string()))}).collect()
}

pub fn format_env(values:&[(String,String)])->String{values.iter().map(|(key,value)|format!("{key}={value}")).collect::<Vec<_>>().join("\n")}
