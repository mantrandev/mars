import type { ImportPayload } from '../types';
import { parseMars } from './mars';
import { isPostman, parsePostman } from './postman';

export { parseBruno } from './bruno';
export { parseCurl } from './curl';
export { stringifyMars } from './mars';

export const parseJsonFile = (content: string): ImportPayload => {
  let file: unknown;
  try {
    file = JSON.parse(content);
  } catch {
    throw new Error('File is not valid JSON');
  }
  if (isPostman(file)) {
    return parsePostman(file);
  }
  return parseMars(file);
};
