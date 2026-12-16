/** Every IANA zone the mock hub accepts, as the real hub takes chrono-tz's list. */
const ZONES = new Set(Intl.supportedValuesOf("timeZone"));
// Intl leaves out the links it canonicalises; UTC and Etc/UTC are real IANA ids.
ZONES.add("UTC");
ZONES.add("Etc/UTC");

export const knownZone = (z: string) => ZONES.has(z);
export const allZones = () => [...ZONES].sort();
