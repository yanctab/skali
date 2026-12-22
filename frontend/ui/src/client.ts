import { createClient } from "@skali/client";

export const client = createClient(window.fetch.bind(window));
