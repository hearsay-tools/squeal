// The scene of looks.mjs in a small project: 20 tests, no more files. What does one more question to git cost? (032-1422)
import scene from "./looks.mjs";

const files = 20;
export default {
  ...scene,
  files,
  write(s) {
    scene.write({ put: (path, text) => path.startsWith("data/") || s.put(path, text), test: (i) => s.test(i) });
  },
};
