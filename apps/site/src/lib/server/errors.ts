// The error-code page's rows. One home for the codes and their messages: the installed package's
// `ERROR_MESSAGES`. Nothing is typed here.
import { ERROR_MESSAGES } from '@i7r.tech/moveby';

export interface ErrorRow {
  code: string;
  message: string;
}

export function errorRows(): ErrorRow[] {
  return Object.entries(ERROR_MESSAGES).map(([code, message]) => ({ code, message }));
}
