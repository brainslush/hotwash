#define MAINPREFIX z
#define PREFIX hotwash

#define MAJOR 0
#define MINOR 1
#define PATCHLVL 0
#define BUILD 0

#define VERSION MAJOR.MINOR
#define VERSION_STR MAJOR.MINOR.PATCHLVL.BUILD
#define VERSION_AR MAJOR,MINOR,PATCHLVL,BUILD

#define REQUIRED_VERSION 2.18

// The messages between a client with the mod and the server (fnc_hello): other numbers do not mix.
#define PROTOCOL 1
// On the server: whether man U's owner records him itself (hotwash_clOn: machine -> [from when, ...]).
#define CLIENT_HAS(U) (count hotwash_clOn > 0 && { time >= ((hotwash_clOn getOrDefault [owner U, [1e11]]) select 0) })
// On a client: the server's mission time now, s, by the measured clock (fnc_clockBack), and as a row's t.
#define CLIENT_NOW (diag_tickTime + hotwash_clOffset)
#define CLIENT_MS ((CLIENT_NOW * 1000) toFixed 0)
// On a client: whether man U's events are this machine's to record now.
#define CLIENT_OWNS(U) (hotwash_clRec && { local U } && { CLIENT_NOW >= hotwash_clFrom })
