// Payments on Stripe. The only module allowed to name the Stripe SDK.
import Stripe from "stripe";

export function client(secret: string): Stripe {
  return new Stripe(secret);
}
