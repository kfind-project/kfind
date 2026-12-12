const aliases = new Map([
  ["auto", "auto"],
  ["utf-8", "utf-8"],
  ["utf-16le", "utf-16le"],
  ["utf-16be", "utf-16be"],
  ["cp949", "cp949"],
  ["euc-kr", "cp949"],
  ["windows-949", "cp949"],
]);

export function inputEncoding(value) {
  const encoding = aliases.get(value);
  if (encoding === undefined) {
    throw new Error(`알 수 없는 입력 인코딩입니다: ${value}`);
  }
  return encoding;
}
