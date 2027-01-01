# When a repository was moved or renamed

Hopper knows a worksite by its folder. If you move or rename the repository, tell Hopper where it is now. Its channels,
tickets, notes, routines and settings stay, and its agents go on in the same conversations.

Until you do, nothing new starts in that worksite, and git does not work in the working copies of its agents.

## Change the folder

1. Move or rename the repository yourself. Hopper moves no folder.
2. Open **Settings**, **Worksites**, and press **Name and folder** under the worksite.
3. Enter the new folder by its full path, and press **Next**. Nothing has changed yet.
4. Read what it means. Hopper names the agents that it restarts once. What they are in the middle of is cut off.
5. Press **Change the folder**.

An engine can ask you whether you trust the new folder. The agent then waits for you, and you answer in **Terminal** on
its page.

Old links and bookmarks go on working.

If the folder is on a disk that is not connected, connect the disk. You need not change anything then.

## When Hopper asks whether you are sure

Hopper asks git whether the new folder is the same repository. Sometimes git cannot tell, such as when the old folder is
gone and no agent ever had a working copy, or when the folder is not in git. Look at the path again, and tick the box if
it is right.

## When you cloned the repository again

You can give the folder of a new clone too, once no Job is open: the work of a Job is tied to the repository that it
began in. Hopper names the Jobs that are in the way. The Foreman gets a new checkout in the clone, and its old one is
left as it is.

Hopper refuses another repository. Add that as a worksite of its own.

## Change only the name

The same place has the **Name** that the web app shows. Changing it restarts nobody. Left empty, it is the folder's own
name. You can also change the name together with the folder.
