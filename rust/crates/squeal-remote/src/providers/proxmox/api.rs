use super::{GuestType, ProxmoxApi, ProxmoxError, ProxmoxState, tls::encode};
use crate::provider::MachineResult;
use squeal_json::{Value, object};
use std::sync::atomic::AtomicBool;
impl ProxmoxApi {
    pub fn next_id(&self, after: Option<i64>, cancel: Option<&AtomicBool>) -> MachineResult<i64> {
        let get = |form| id_of(&self.call("GET", "/cluster/nextid", form, cancel)?);
        let lowest = get(Value::Null)?;
        let Some(after) = after.filter(|n| lowest <= *n) else {
            return Ok(lowest);
        };
        let end = after.checked_add(99).ok_or("invalid VMID")?;
        for id in after + 1..=end {
            match get(squeal_json::object! {"vmid"=>id}) {
                Err(e)
                    if e.downcast_ref::<ProxmoxError>()
                        .is_some_and(|e| e.status == 400) =>
                {
                    ()
                }
                result => return result,
            }
        }
        Err(format!("Proxmox has no free VMID from {} to {end}", after + 1).into())
    }
}
pub(super) fn id_of(v: &Value) -> MachineResult<i64> {
    crate::settings::whole(v)
        .and_then(|n| i64::try_from(n).ok())
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| "Proxmox answered no VMID".into())
}

pub(super) fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|v| v.as_object().is_some())
}

impl ProxmoxApi {
    pub fn resolve_template(&self, cancel: Option<&AtomicBool>) -> MachineResult<i64> {
        let s = &self.settings;
        let Some(name) = s.template.as_str() else {
            return id_of(&s.template);
        };
        let (node, kind) = (&s.pve_node, s.guest_type);
        let data = self.call(
            "GET",
            &format!("/nodes/{}/{kind}", encode(node)),
            Value::Null,
            cancel,
        )?;
        let found: Vec<_> = list(&data)
            .filter(|v| v["name"] == name && id_of(&v["template"]).ok() == Some(1))
            .collect();
        match found.as_slice(){
            [one]=>id_of(&one["vmid"]),
            []=>Err(format!("Proxmox node {node} has no {kind} template named \"{name}\"").into()),
            _=>Err(format!("Proxmox node {node} has {} {kind} templates named \"{name}\"; name one by its VMID",found.len()).into()),
        }
    }
    pub fn exists_in_pool(
        &self,
        pool: &str,
        vmid: i64,
        kind: Option<GuestType>,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<bool> {
        let data = self.call(
            "GET",
            &format!("/pools/{}", encode(pool)),
            Value::Null,
            cancel,
        )?;
        Ok(list(&data["members"]).any(|v| {
            id_of(&v["vmid"]).ok() == Some(vmid) && kind.is_none_or(|k| v["type"] == k.as_str())
        }))
    }
    pub(super) fn present(
        &self,
        state: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<bool> {
        self.exists_in_pool(&state.pool, state.vmid, Some(state.guest_type), cancel)
    }
    fn guest_read(
        &self,
        state: &ProxmoxState,
        suffix: &str,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Value>> {
        let path = format!("{}/{suffix}", state.path());
        match self.call("GET", &path, Value::Null, cancel) {
            Err(e)
                if e.downcast_ref::<ProxmoxError>()
                    .is_some_and(|e| matches!(e.status, 403 | 404 | 500))
                    && !self.present(state, cancel)? =>
            {
                Ok(None)
            }
            result => result.map(Some),
        }
    }
    pub fn inspect_status(
        &self,
        state: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Value>> {
        let status = self.guest_read(state, "status/current", cancel)?;
        if status
            .as_ref()
            .is_some_and(|v| v["status"].as_str().is_none())
        {
            return Err(format!(
                "Proxmox {} {} answered no status",
                state.guest_type, state.vmid
            )
            .into());
        }
        Ok(status)
    }
    pub fn inspect_config(
        &self,
        state: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Value>> {
        Ok(self.guest_read(state, "config", cancel)?.map(|v| {
            if v.as_object().is_some() {
                v
            } else {
                object! {}
            }
        }))
    }
    pub fn interfaces(
        &self,
        state: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Value>> {
        let vm = state.guest_type == GuestType::Qemu;
        let suffix = if vm {
            "agent/network-get-interfaces"
        } else {
            "interfaces"
        };
        let path = format!("{}/{suffix}", state.path());
        match self.call("GET", &path, Value::Null, cancel) {
            Err(e)
                if vm
                    && e.downcast_ref::<ProxmoxError>().is_some_and(|e| {
                        e.status == 500 && e.reason.to_ascii_lowercase().contains("not running")
                    }) =>
            {
                Ok(None)
            }
            result => result.map(|v| Some(if vm { v["result"].clone() } else { v })),
        }
    }
    // Never abort a write in flight. Its UPID is the handle for cancellation.
    fn write_task(
        &self,
        method: &str,
        path: &str,
        form: Value,
        nullable: bool,
    ) -> MachineResult<Option<String>> {
        let data = self.call(method, path, form, None)?;
        if nullable && data.is_null() {
            return Ok(None);
        }
        let upid = data
            .as_str()
            .filter(|s| s.starts_with("UPID:"))
            .ok_or_else(|| format!("Proxmox {method} {path} answered no task id"))?;
        Ok(Some(upid.into()))
    }
    pub fn clone_guest(
        &self,
        template: i64,
        vmid: i64,
        name: &str,
        description: &str,
    ) -> MachineResult<String> {
        let s = &self.settings;
        let path = format!(
            "/nodes/{}/{}/{template}/clone",
            encode(&s.pve_node),
            s.guest_type
        );
        let key = if s.guest_type == GuestType::Qemu {
            "name"
        } else {
            "hostname"
        };
        let form = object! {"newid"=>vmid,key=>name,"pool"=>&s.pool,"full"=>s.full,"storage"=>s.storage.as_ref(),"description"=>description};
        Ok(self.write_task("POST", &path, form, false)?.unwrap())
    }
    pub fn configure(
        &self,
        state: &ProxmoxState,
        key: Option<&str>,
    ) -> MachineResult<Option<String>> {
        let s = &self.settings;
        let path = format!("{}/config", state.path());
        if state.guest_type == GuestType::Lxc {
            let form = object! {"cores"=>s.cores,"memory"=>s.memory_mb,"tags"=>"squeal"};
            self.call("PUT", &path, form, None)?;
            return Ok(None);
        }
        // The key itself must be URL encoded inside the form value.
        let form = object! {"cores"=>s.cores,"memory"=>s.memory_mb,"cpu"=>s.cpu.as_ref(),"ciuser"=>&s.ssh_user,"tags"=>"squeal","sshkeys"=>key.map(encode)};
        self.write_task("POST", &path, form, true)
    }
    pub fn resize_disk(
        &self,
        state: &ProxmoxState,
        disk: &str,
        size: &str,
    ) -> MachineResult<Option<String>> {
        self.write_task(
            "PUT",
            &format!("{}/resize", state.path()),
            object! {"disk"=>disk,"size"=>size},
            true,
        )
    }
    pub fn power(&self, state: &ProxmoxState, action: &str, form: Value) -> MachineResult<String> {
        let path = format!("{}/status/{}", state.path(), encode(action));
        Ok(self.write_task("POST", &path, form, false)?.unwrap())
    }
    pub fn destroy(&self, state: &ProxmoxState) -> MachineResult<String> {
        Ok(self
            .write_task("DELETE", &state.path(), object! {"purge"=>1}, false)?
            .unwrap())
    }
}
