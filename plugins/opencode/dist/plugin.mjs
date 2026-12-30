import { shim } from "./native.mjs";
export default { id: "squeal", async server(input) { return (await shim("opencode")).server(input); } };
