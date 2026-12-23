import { zhCN, type Dict } from "./zh-CN";
import { enUS } from "./en-US";

export function getDict(lang: string): Dict {
  return lang === "en-US" ? enUS : zhCN;
}
