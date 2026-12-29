import type { Client } from "@skali/client";
import type { NewLink } from "./SetupLink";

/**
 * Invites the address, or without one registers the name. Gives the link to
 * show, which a registered user has none of.
 */
export async function addUser(
  client: Client,
  { email, name }: { email: string; name: string },
): Promise<NewLink | null> {
  const address = email.trim();
  if (address === "") {
    await client.registerUser(name.trim());
    return null;
  }
  // Without a name, the server takes one from the email
  const { user, link } = await client.inviteUser({
    email: address,
    name: name.trim() || undefined,
  });
  return { userId: user.id, email: user.email ?? address, link };
}
