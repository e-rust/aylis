

def tmrAviso_timer(aylis, event):
    aylis.api_send("tique", group="avisos")
