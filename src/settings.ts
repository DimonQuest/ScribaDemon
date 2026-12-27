export async function changeSetting(value: boolean, save: (next: boolean) => Promise<void>) {
  try {
    await save(!value);
    return { value: !value, error: "" };
  } catch (error) {
    return { value, error: String(error) };
  }
}
