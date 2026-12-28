import { useEffect, useState } from "preact/hooks";

const PHONE = "(max-width: 47.99rem)";

/** Whether the screen is a phone's, where what lies on top of a page covers all of it. */
export function usePhone(): boolean {
  const [phone, setPhone] = useState(() => matchMedia(PHONE).matches);
  useEffect(() => {
    const media = matchMedia(PHONE);
    const read = () => setPhone(media.matches);
    media.addEventListener("change", read);
    return () => media.removeEventListener("change", read);
  }, []);
  return phone;
}
