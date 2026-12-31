import { shim } from "./native.mjs";
export default async api => (await shim("pi"))(api);
