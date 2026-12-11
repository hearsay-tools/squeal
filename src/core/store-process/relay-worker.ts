import { MessageChannel, type MessagePort, Worker } from "node:worker_threads";
import type { RelayAnswer, RelayData, RelayMessage } from "./relay-thread.js";

/** The relay thread's script and its Node options. */
export interface RelayScript {
  readonly script: string;
  readonly execArgv?: readonly string[];
}

/**
 * One code-store relay thread, as `CodeRelay` holds it (row 021-36). Since
 * spec 025 D17 (row 025-54) a relay may replace its thread at the daemon's
 * idle release, so each thread's port, answers and end are its own.
 */
export class RelayWorker {
  readonly #worker: Worker;
  readonly #port: MessagePort;
  #exited = false;
  readonly exit: Promise<void>;

  constructor(
    thread: RelayScript,
    data: Omit<RelayData, "port">,
    answer: (answer: RelayAnswer, from: RelayWorker) => void,
  ) {
    const { port1, port2 } = new MessageChannel();
    const workerData: RelayData = { ...data, port: port2 };
    this.#worker = new Worker(thread.script, {
      workerData,
      transferList: [port2],
      ...(thread.execArgv === undefined ? {} : { execArgv: [...thread.execArgv] }),
    });
    this.#worker.on("error", () => {});
    this.exit = new Promise<void>((resolve) => {
      this.#worker.once("exit", () => {
        this.#exited = true;
        resolve();
      });
    });
    this.#worker.unref();
    port1.on("message", (message: RelayAnswer) => answer(message, this));
    // Held open only while it owes an answer (`hold`).
    port1.unref();
    this.#port = port1;
  }

  /** Review of 0.1.571 B4: the thread ended (also before its close, as at a failed start). */
  get exited(): boolean {
    return this.#exited;
  }

  post(message: RelayMessage): void {
    this.#port.postMessage(message);
  }

  /** Whether the port keeps the daemon's event loop alive: while an answer is owed. */
  hold(owed: boolean): void {
    if (owed) this.#port.ref();
    else this.#port.unref();
  }

  /** V8's heap in use in the thread, bytes; `null` when it cannot be read within `ms`. */
  async heapInUse(ms: number): Promise<number | null> {
    const read = this.#worker.getHeapStatistics().then(
      (stats) => stats.used_heap_size,
      () => null,
    );
    return Promise.race([read, cap(ms).then(() => null)]);
  }

  /** A thread that handed its lease over (`handedOver`) ends once its port is closed. */
  dismiss(): void {
    this.#port.close();
  }

  /** Tells the thread to close, waits up to `ms`, then ends it. */
  async close(leaving: boolean, ms: number): Promise<void> {
    if (!this.#exited) {
      this.post({ close: true, leaving });
      await Promise.race([this.exit, cap(ms)]);
      if (!this.#exited) {
        await this.#worker.terminate().catch(() => {});
        await Promise.race([this.exit, cap(1_000)]);
      }
    }
    this.#port.close();
  }
}

const cap = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms).unref());
