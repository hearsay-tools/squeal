// Throwaway: one exact-text replacement in a bundle; fails unless the anchor occurs once.
export const rep = (text, from, to) => {
  const n = text.split(from).length - 1;
  if (n !== 1) throw new Error(`patch anchor found ${n} times: ${from.slice(0, 80)}`);
  return text.replace(from, to);
};
