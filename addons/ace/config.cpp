#include "script_component.hpp"

// ACE medical as a plugin of the core (design 6.5, docs/plugins.md): the tables ace.settings,
// ace.wound, ace.uncon, ace.death. Loaded only with ACE medical (skipWhenMissingDependencies), so
// the same mod folder serves servers with and without ACE.
class CfgPatches {
    class ADDON {
        name = "hotwash: ACE medical";
        units[] = {};
        weapons[] = {};
        requiredVersion = REQUIRED_VERSION;
        requiredAddons[] = {"hotwash_main", "ace_medical"};
        skipWhenMissingDependencies = 1;
        author = "hotwash";
        VERSION_CONFIG;
    };
};

class Extended_PostInit_EventHandlers {
    class ADDON {
        init = QUOTE(call COMPILE_SCRIPT(XEH_postInit));
    };
};
