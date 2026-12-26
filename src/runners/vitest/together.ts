/*
 * Row 032-994: calls of one kind that wait in a lane one behind the other are
 * answered in one turn of it, their work overlapping. A walk of imports waits
 * most of its time for Vite's transforms, so walks one at a time left most of
 * the machine idle through a first listing.
 */

interface Waiting<A, R> {
  readonly arg: A;
  readonly resolve: (value: R) => void;
  readonly reject: (error: unknown) => void;
}

/** As many as the engine asks ahead: a turn holds its answers in memory, and the calls behind it wait for it. */
const MOST = 32;

/** The calls of one turn. */
export class Turn<A, R> {
  #left: Waiting<A, R>[] = [];

  add(call: Waiting<A, R>): void {
    this.#left.push(call);
  }

  get left(): number {
    return this.#left.length;
  }

  /**
   * Does the work of every call left. Before this row each call looked at the
   * instance anew, so an answer is kept only while it is not `stale` as it
   * comes; the others stay left. The first call's always counts: it had its look.
   */
  async answer(work: (arg: A) => Promise<R>, stale: () => Promise<boolean>): Promise<void> {
    const again = new Set<Waiting<A, R>>();
    const one = async (call: Waiting<A, R>, first: boolean) => {
      const tell = await work(call.arg).then(
        (value) => () => call.resolve(value),
        (error: unknown) => () => call.reject(error),
      );
      if (!first && (await stale())) again.add(call);
      else tell();
    };
    await Promise.all(
      this.#left.map((call, i) => one(call, i === 0).catch((error) => call.reject(error))),
    );
    this.#left = this.#left.filter((call) => again.has(call));
  }

  fail(error: unknown): void {
    for (const call of this.#left.splice(0)) call.reject(error);
  }
}

/** Joins a call to the turn that waits, while no other call stands behind that one. */
export class Together<A, R> {
  #open: Turn<A, R> | null = null;

  /** Another call stands behind the turn that waits: a later call may not overtake it. */
  close(): void {
    this.#open = null;
  }

  /** `queue` puts a new turn into the lane, whose start is `begin`: from there on no call joins it. */
  ask(arg: A, queue: (begin: () => Turn<A, R>) => Promise<void>): Promise<R> {
    return new Promise<R>((resolve, reject) => {
      const call = { arg, resolve, reject };
      if (this.#open !== null && this.#open.left < MOST) {
        this.#open.add(call);
        return;
      }
      const turn = new Turn<A, R>();
      turn.add(call);
      const begin = () => {
        if (this.#open === turn) this.#open = null;
        return turn;
      };
      queue(begin).catch((error) => turn.fail(error));
      this.#open = turn;
    });
  }
}
