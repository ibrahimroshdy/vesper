/**
 * One message mapping: an error says what to do next, in one line. The hub's own words are
 * kept for a refusal meant for a person (a 4xx sentence); status codes never reach the screen.
 */
import { HubError } from "../api/client";

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof HubError) {
    switch (error.status) {
      case 401:
        return "Your session ended. Sign in again.";
      case 429:
        return error.message || "Too many tries. Wait a minute and try again.";
      case 400:
      case 403:
      case 404:
      case 409:
      case 422:
      case 503:
        return error.message || "That was not accepted. Check it and try again.";
      default:
        return "The hub had a problem. Try again in a moment.";
    }
  }
  if (error instanceof TypeError) return "Can't reach the hub. Check the connection and try again.";
  return "Something went wrong. Try again.";
}
