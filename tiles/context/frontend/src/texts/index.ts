import { texts } from "@skali/kit";
import { en } from "./en";
import { sv } from "./sv";

export const contextTexts = texts({ en, sv });

/**
 * The section a new document starts in. It is stored with the document, so it
 * is the same in every language: a library that has it already gets no second one.
 */
export const usualSection = "Documents";
