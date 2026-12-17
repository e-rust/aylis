export function tmrAviso_timer(aylis: Aylis) {
    aylis.apiSend({ group: "avisos" }, "tique");
}
