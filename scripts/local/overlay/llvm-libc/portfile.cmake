# The math functions of LLVM libc are header-only, so this installs the headers of libc/ and builds nothing.
set(VCPKG_BUILD_TYPE release)

# NB: Double sinh, cosh and tanh are not in a release yet, so the version is a commit of main. From LLVM 24, this can
#     take https://github.com/llvm/llvm-project/releases/download/llvmorg-${VERSION}/llvm-project-${VERSION}.src.tar.xz.
# Brawzer : les archives GitHub sont inaccessibles ici. On récupère le commit par git et on n'archive que libc/.
set(ARCHIVE "${DOWNLOADS}/llvm-project-${VERSION}.tar.gz")
if(NOT EXISTS "${ARCHIVE}")
    set(z_gitdir "${DOWNLOADS}/git-cache/llvm-project.git")
    file(MAKE_DIRECTORY "${z_gitdir}")
    if(NOT EXISTS "${z_gitdir}/HEAD")
        execute_process(COMMAND git init --bare "${z_gitdir}" OUTPUT_QUIET ERROR_QUIET)
    endif()
    execute_process(COMMAND git --git-dir=${z_gitdir} fetch --quiet --depth 1 https://github.com/llvm/llvm-project.git "${VERSION}" RESULT_VARIABLE z_rc ERROR_VARIABLE z_err)
    if(NOT z_rc EQUAL 0)
        message(FATAL_ERROR "git fetch de llvm-project@${VERSION} impossible : ${z_err}")
    endif()
    execute_process(COMMAND git --git-dir=${z_gitdir} archive --format=tar.gz --prefix=llvm-project-${VERSION}/ -o "${ARCHIVE}.partial" FETCH_HEAD libc RESULT_VARIABLE z_rc ERROR_VARIABLE z_err)
    if(NOT z_rc EQUAL 0)
        message(FATAL_ERROR "git archive de llvm-project@${VERSION} impossible : ${z_err}")
    endif()
    file(RENAME "${ARCHIVE}.partial" "${ARCHIVE}")
endif()

# The archive holds all of llvm-project, so only libc/ is extracted.
set(SOURCE_PATH "${CURRENT_BUILDTREES_DIR}/src")
file(REMOVE_RECURSE "${SOURCE_PATH}")
file(MAKE_DIRECTORY "${SOURCE_PATH}")
vcpkg_execute_required_process(
    COMMAND "${CMAKE_COMMAND}" -E tar xzf "${ARCHIVE}" "llvm-project-${VERSION}/libc"
    WORKING_DIRECTORY "${SOURCE_PATH}"
    LOGNAME extract
)
set(LIBC_PATH "${SOURCE_PATH}/llvm-project-${VERSION}/libc")

# The headers the math functions include, at their paths under libc/.
foreach(directory hdr include shared src/__support src/string/memory_utils)
    get_filename_component(destination "${CURRENT_PACKAGES_DIR}/include/llvm-libc/${directory}" DIRECTORY)
    file(INSTALL "${LIBC_PATH}/${directory}" DESTINATION "${destination}" FILES_MATCHING PATTERN "*.h")
endforeach()

# FILES_MATCHING leaves the directories that hold no headers behind empty.
file(GLOB_RECURSE directories LIST_DIRECTORIES true "${CURRENT_PACKAGES_DIR}/include/*")
list(SORT directories ORDER DESCENDING)
foreach(directory IN LISTS directories)
    file(GLOB children "${directory}/*")
    if(IS_DIRECTORY "${directory}" AND NOT children)
        file(REMOVE_RECURSE "${directory}")
    endif()
endforeach()

vcpkg_install_copyright(FILE_LIST "${LIBC_PATH}/LICENSE.TXT")
