/*
 * The Vulkan functions that ggml calls by name, looked up when the engine starts.
 *
 * ggml gets nearly all of Vulkan through vkGetInstanceProcAddr, but it is linked to that
 * function and two others. Linked to the system's Vulkan library, a program does not even start
 * on a PC that has none: a server, a virtual machine, a PC without a graphics driver. These
 * definitions take the place of the library's. Without the library they answer that Vulkan
 * cannot be started, which ggml takes for "no graphics card".
 */
#include <stddef.h>
#include <string.h>
#include <vulkan/vulkan.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

static PFN_vkGetInstanceProcAddr get_instance_proc_addr;
static PFN_vkGetPhysicalDeviceFeatures2 get_physical_device_features2;
static PFN_vkCmdCopyBuffer cmd_copy_buffer;

/*
 * Loads the system's Vulkan library, for the life of the process. Returns 1 if it is there.
 * Call it once, before anything of ggml.
 */
int sd_vulkan_open(void) {
#ifdef _WIN32
    /* A graphics driver installs it in the system folder. Nowhere else, so that a file of this
       name beside the application is not run. */
    HMODULE lib = LoadLibraryExW(L"vulkan-1.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!lib) return 0;
#define FIND(type, name) ((type)(void (*)(void))GetProcAddress(lib, name))
#else
    void *lib = dlopen("libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) return 0;
#define FIND(type, name) ((type)dlsym(lib, name))
#endif
    PFN_vkGetInstanceProcAddr get = FIND(PFN_vkGetInstanceProcAddr, "vkGetInstanceProcAddr");
    get_physical_device_features2 =
        FIND(PFN_vkGetPhysicalDeviceFeatures2, "vkGetPhysicalDeviceFeatures2");
    cmd_copy_buffer = FIND(PFN_vkCmdCopyBuffer, "vkCmdCopyBuffer");
    /* A library of Vulkan 1.0 lacks the second one. ggml needs 1.2. */
    if (!get || !get_physical_device_features2 || !cmd_copy_buffer) return 0;
    get_instance_proc_addr = get;
    return 1;
}

static VKAPI_ATTR VkResult VKAPI_CALL no_vulkan(uint32_t *version) {
    (void)version;
    return VK_ERROR_INITIALIZATION_FAILED;
}

VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL vkGetInstanceProcAddr(VkInstance instance,
                                                               const char *name) {
    if (get_instance_proc_addr) return get_instance_proc_addr(instance, name);
    /* The first function ggml calls, without a check that there is one. */
    if (strcmp(name, "vkEnumerateInstanceVersion") == 0) return (PFN_vkVoidFunction)no_vulkan;
    return NULL;
}

/* Only reached with a device, and so with the library. */
VKAPI_ATTR void VKAPI_CALL vkGetPhysicalDeviceFeatures2(VkPhysicalDevice device,
                                                        VkPhysicalDeviceFeatures2 *features) {
    get_physical_device_features2(device, features);
}

VKAPI_ATTR void VKAPI_CALL vkCmdCopyBuffer(VkCommandBuffer commands, VkBuffer from, VkBuffer to,
                                           uint32_t count, const VkBufferCopy *regions) {
    cmd_copy_buffer(commands, from, to, count, regions);
}
