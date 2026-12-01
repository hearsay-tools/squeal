import type { ProxmoxApi } from "./api.js";
import { type ProxmoxState, type ProxmoxTiming, retrying } from "./machine.js";

/*
 * Spec 029 D6.5 (row 029-07): `diskGb` grows a fresh clone's root disk,
 * never shrinks it (Proxmox refuses a smaller size). The root disk is a
 * container's `rootfs`; a VM's is its boot disk: `bootdisk`, else the
 * first disk of `boot: order=...`, else the first of `scsi0`, `virtio0`,
 * `sata0`, `ide0` it has.
 */

const UNIT_GB: Readonly<Record<string, number>> = {
  K: 1 / 1024 / 1024,
  M: 1 / 1024,
  G: 1,
  T: 1024,
};

/** The size in GiB a disk's config value names (`...,size=32G`), or `null`. */
export function sizeGbOf(value: unknown): number | null {
  if (typeof value !== "string") return null;
  const found = /(?:^|,)size=(\d+(?:\.\d+)?)([KMGT])(?:,|$)/i.exec(value);
  if (found === null) return null;
  return Number(found[1]) * (UNIT_GB[(found[2] ?? "").toUpperCase()] ?? Number.NaN);
}

/** Proxmox QEMU block-device keys; excludes NICs (`net0`), EFI/TPM, and non-disk boot entries. */
const QEMU_DISK_KEY = /^(?:scsi|virtio|sata|ide)\d+$/;

function isDisk(config: Readonly<Record<string, unknown>>, key: string): boolean {
  if (!QEMU_DISK_KEY.test(key)) return false;
  const value = config[key];
  return typeof value === "string" && !/media=cdrom|cloudinit/.test(value);
}

/** The key of the guest's root disk in its config, or `null` when none is found. */
export function rootDiskOf(
  type: ProxmoxState["guestType"],
  config: Readonly<Record<string, unknown>>,
): string | null {
  if (type === "lxc") return "rootfs";
  const order =
    typeof config.boot === "string"
      ? (/order=([^,]+)/.exec(config.boot)?.[1]?.split(";") ?? [])
      : [];
  const candidates = [
    ...(typeof config.bootdisk === "string" ? [config.bootdisk] : []),
    ...order,
    "scsi0",
    "virtio0",
    "sata0",
    "ide0",
  ];
  return candidates.find((key) => isDisk(config, key)) ?? null;
}

/** Grows the guest's root disk to `diskGb` when it is smaller; throws if no root disk of known size is found. */
export async function growDisk(
  api: ProxmoxApi,
  state: ProxmoxState,
  diskGb: number,
  timing: ProxmoxTiming,
  signal?: AbortSignal,
): Promise<void> {
  const { node, guestType, vmid, pool } = state;
  const config = await api.inspectConfig(node, guestType, vmid, pool, signal);
  const disk = config === null ? null : rootDiskOf(guestType, config);
  const size = disk === null || config === null ? null : sizeGbOf(config[disk]);
  if (disk === null || size === null) {
    throw new Error(
      `Proxmox ${guestType} ${vmid}: no root disk of known size to grow to ${diskGb} GiB`,
    );
  }
  if (diskGb <= size) return;
  await retrying(
    timing.configRetries,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      const upid = await api.resizeDisk(node, guestType, vmid, disk, `${diskGb}G`);
      if (upid !== null) await api.waitTask(node, upid, signal);
    },
    signal,
  );
}
