#include "script_component.hpp"

class CfgPatches {
    class ADDON {
        name = "hotwash";
        units[] = {};
        weapons[] = {};
        requiredVersion = REQUIRED_VERSION;
        requiredAddons[] = {"cba_main"};
        author = "hotwash";
        VERSION_CONFIG;
    };
};

#include "CfgEventHandlers.hpp"
